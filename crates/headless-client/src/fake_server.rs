//! Fake login and game server with the synthetic world (`retro_game::synthetic`): three maps linked by exits, one
//! NPC, a monster group that strolls around, movement checked by the same rule as the reference server
//! (`retro_game::pathfinding::check`), map change on exit cells, chat and stats.
//!
//! Used by the integration tests (the real server does not run here) and by the window demo without a server.

use retro_game::grid::Grid;
use retro_game::pathfinding::{check, compress, expand, find_path, PathCheck, PathOptions};
use retro_game::synthetic::{self, SyntheticMap};
use retro_protocol::fight::{FightAction, FightJoin, FightPlaces, FighterTurnState};
use retro_protocol::frame::{server_frame, Flow, FrameReader};
use retro_protocol::ids::*;
use retro_protocol::inventory::{
    CarriedItem, FriendEntry, GuildMember, JobProgress, JobSkill, JobSkills, PartyMember, QuestEntry, QuestStatus,
    ShopOffer, TradeItem,
};
use retro_protocol::map::{Actor, ActorChange, ChatMessage, LearnedSpell, Stats};
use retro_protocol::path::{encode_cell, MovePath};
use retro_protocol::server::{CharacterSummary, CreationRefusal, SelectedCharacter, ServerStatus};
use retro_protocol::{cipher, ClientMessage as C, ClientPhase, ServerMessage as S};
use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const LOGIN_KEY: &str = "abcdefghijklmnopqrstuvwxyzABCDEF";
pub const TICKET: &str = "bilhete-do-mundo-sintetico";
pub const SERVER: ServerId = ServerId(601);
/// Key of the synthetic maps (the synthetic data pack has the maps in plain text; the key only goes through the
/// protocol).
pub const MAP_KEY: &str = "73696e746574696361";
pub const NPC_ID: i64 = -1;
/// The fake neighbor: another player standing on the first map, who accepts every trade, offers five kamas and one
/// sword, and confirms as soon as the character does.
pub const NEIGHBOR_ID: i64 = 900;
pub const NEIGHBOR_NAME: &str = "Vizinho";
pub const NEIGHBOR_KAMAS: i64 = 5;
/// Nickname of the account of the neighbor.
pub const NEIGHBOR_NICKNAME: &str = "vizinho-conta";
/// The guild the character starts in, and its old member.
pub const FAKE_GUILD: &str = "Guilda dos Blocos";
pub const FAKE_GUILD_MEMBER: &str = "Bloco Velho";
/// The fake banker (NPC number 3): its only answer opens the bank, which starts with two swords and fifty kamas.
pub const BANKER_ID: i64 = -3;
pub const FAKE_BANK_KAMAS: i64 = 50;
/// The fake merchant (NPC number 2 of the synthetic lang: it talks and has a shop).
pub const MERCHANT_ID: i64 = -2;
/// What the fake merchant sells: item model and price in kamas. It buys anything back for one kama each.
pub const FAKE_SHOP: [(u32, i64); 2] = [(100, 10), (101, 250)];
pub const GROUP_ID: i64 = -2;
/// The gathering of the fake server: the skill, the map graphic it works on, how long it takes, what it gives (model
/// and quantity) and the job experience of each use.
pub const GATHER_SKILL: u32 = 6;
pub const GATHER_GRAPHIC: u16 = 10;
pub const GATHER_MS: u64 = 4000;
pub const GATHER_REWARD: (u32, u32) = (100, 2);
pub const GATHER_XP: i64 = 10;
/// The crafting of the fake server: the skill, the map graphic of the workbench, how many ingredients fit, the one
/// recipe it knows (ingredient model and quantity, item model made) and the job experience of each item made.
pub const CRAFT_SKILL: u32 = 7;
pub const CRAFT_GRAPHIC: u16 = 13;
pub const CRAFT_SLOTS: u32 = 2;
pub const CRAFT_RECIPE: ((u32, u32), u32) = ((100, 2), 101);
pub const CRAFT_XP: i64 = 5;

#[derive(Debug, Clone)]
pub struct WorldConfig {
    pub account: String,
    pub password: String,
    /// Characters that already exist on the account (name, breed).
    pub existing: Vec<(String, u16)>,
    /// How often the monster group walks (none = standing still).
    pub stroll: Option<Duration>,
}

impl Default for WorldConfig {
    fn default() -> Self {
        WorldConfig {
            account: "conta".into(),
            password: "segredo".into(),
            existing: vec![],
            stroll: Some(Duration::from_secs(3)),
        }
    }
}

struct Character {
    id: i64,
    name: String,
    breed: u16,
    gender: Gender,
    colors: [Color; 3],
    map: u32,
    cell: i32,
    direction: u8,
}

struct World {
    maps: BTreeMap<u32, (SyntheticMap, Grid)>,
    characters: Vec<Character>,
    next_id: i64,
}

/// The running server: ports and the record of everything the client sent (`login:` or `jogo:` before the line).
pub struct FakeServer {
    pub login_port: u16,
    pub game_port: u16,
    pub received: Arc<Mutex<Vec<String>>>,
}

impl FakeServer {
    /// Starts login and game on free ports of 127.0.0.1. The threads stay alive until the process ends and serve one
    /// connection at a time.
    pub fn start(cfg: WorldConfig) -> std::io::Result<Self> {
        let login = TcpListener::bind("127.0.0.1:0")?;
        let game = TcpListener::bind("127.0.0.1:0")?;
        let login_port = login.local_addr()?.port();
        let game_port = game.local_addr()?.port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let maps = synthetic::maps()
            .into_iter()
            .map(|m| {
                let g = Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
                (m.plain.id, (m, g))
            })
            .collect();
        let mut world = World { maps, characters: Vec::new(), next_id: 100 };
        for (name, breed) in &cfg.existing {
            new_character(&mut world, name, *breed, Gender::Male, [Color::NONE; 3]);
        }
        let world = Arc::new(Mutex::new(world));
        let (r1, c1) = (received.clone(), cfg.clone());
        std::thread::spawn(move || {
            for stream in login.incoming().flatten() {
                login_side(Peer::new(stream, "login", &r1), &c1, game_port);
            }
        });
        let (r2, c2) = (received.clone(), cfg);
        std::thread::spawn(move || {
            for stream in game.incoming().flatten() {
                game_side(Peer::new(stream, "jogo", &r2), &c2, &world);
            }
        });
        Ok(FakeServer { login_port, game_port, received })
    }

    pub fn received(&self) -> Vec<String> {
        self.received.lock().map(|v| v.clone()).unwrap_or_default()
    }
}

fn new_character(m: &mut World, name: &str, breed: u16, gender: Gender, colors: [Color; 3]) -> i64 {
    let id = m.next_id;
    m.next_id += 1;
    let start = synthetic::maps()[0].input;
    m.characters.push(Character {
        id,
        name: name.into(),
        breed,
        gender,
        colors,
        map: synthetic::MAPS[0],
        cell: start,
        direction: 1,
    });
    id
}

struct Peer {
    stream: TcpStream,
    reader: FrameReader,
    name: &'static str,
    received: Arc<Mutex<Vec<String>>>,
}

enum ReadResult {
    Line(String),
    Nothing,
    Closed,
}

impl Peer {
    fn new(stream: TcpStream, name: &'static str, r: &Arc<Mutex<Vec<String>>>) -> Self {
        let _ = stream.set_nodelay(true);
        Peer { stream, reader: FrameReader::new(Flow::FromClient), name, received: r.clone() }
    }
    fn sends(&mut self, m: &S) {
        let _ = self.stream.write_all(&server_frame(&m.write()));
    }
    fn sends_text(&mut self, t: &str) {
        let _ = self.stream.write_all(&server_frame(t));
    }
    /// One line, or nothing if `wait` elapsed with nothing arriving.
    fn read(&mut self, wait: Duration) -> ReadResult {
        let mut buf = [0u8; 4096];
        let end = Instant::now() + wait;
        loop {
            if let Some(l) = self.reader.next_message() {
                if let Ok(mut v) = self.received.lock() {
                    v.push(format!("{}:{l}", self.name));
                }
                return ReadResult::Line(l);
            }
            let now = Instant::now();
            if now >= end {
                return ReadResult::Nothing;
            }
            let _ = self.stream.set_read_timeout(Some((end - now).max(Duration::from_millis(5))));
            match self.stream.read(&mut buf) {
                Ok(0) => return ReadResult::Closed,
                Ok(n) => {
                    if self.reader.feed(&buf[..n]).is_err() {
                        return ReadResult::Closed;
                    }
                }
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(_) => return ReadResult::Closed,
            }
        }
    }
}

fn login_side(mut p: Peer, cfg: &WorldConfig, game_port: u16) {
    p.sends(&S::LoginKey(LOGIN_KEY.into()));
    let mut phase = ClientPhase::AwaitingVersion;
    let (mut account, mut accepted) = (String::new(), false);
    loop {
        let l = match p.read(Duration::from_secs(60)) {
            ReadResult::Line(l) => l,
            ReadResult::Nothing => continue,
            ReadResult::Closed => return,
        };
        let Ok(m) = C::read(&l, phase) else { continue };
        match m {
            C::Version(_) => phase = ClientPhase::AwaitingAccount,
            C::Account(c) => account = c,
            C::Password(s) => {
                accepted = account == cfg.account
                    && cipher::decrypt_password(&s, LOGIN_KEY).ok().as_deref() == Some(&cfg.password);
                phase = ClientPhase::Normal;
            }
            C::RequestQueue if !accepted => {
                p.sends(&S::AccountRefused { reason: 'f', detail: String::new() });
                return;
            }
            C::RequestQueue => {
                p.sends(&S::Nickname(account.clone()));
                p.sends(&S::Community(0));
                p.sends(&S::ServerStatuses(vec![ServerStatus {
                    id: SERVER,
                    state: 1,
                    completeness: 0,
                    can_enter: true,
                }]));
                p.sends(&S::AccountAccepted { moderator: false });
                p.sends(&S::SecretQuestion("sintetico".into()));
            }
            C::RequestServers => p.sends(&S::AccountServers { subscription_ms: 0, servers: vec![(SERVER, 1)] }),
            C::SelectServer(s) if s == SERVER => {
                p.sends(&S::GameAddress { host: "127.0.0.1".into(), port: game_port, ticket: Ticket(TICKET.into()) })
            }
            C::SelectServer(_) => p.sends(&S::ServerRefused("r".into())),
            _ => {}
        }
    }
}

fn summary(x: &Character) -> CharacterSummary {
    CharacterSummary {
        id: CharacterId(x.id),
        name: x.name.clone(),
        level: 1,
        sprite: SpriteId(synthetic::AVATAR_SPRITE),
        colors: x.colors,
        equipment: format!("{:x},{:x},,,", synthetic::SWORD_ITEM, synthetic::HAT_ITEM),
        merchant: false,
        server: SERVER,
        rest: vec!["0".into()],
    }
}

fn actor_from(x: &Character) -> Actor {
    Actor::character(
        x.id,
        &x.name,
        x.breed,
        x.gender.number(),
        CellId(x.cell as u16),
        x.direction,
        SpriteId(synthetic::AVATAR_SPRITE),
        x.colors,
        &[Some(synthetic::SWORD_ITEM), Some(synthetic::HAT_ITEM)],
    )
}

/// A fake fight against the strolling group (one monster), with made-up rules: every spell costs 3 AP, reaches 1 to 6
/// cells and takes 10 life from the fighter on the target cell. The monster passes its turns.
struct FakeFight {
    places: [Vec<i32>; 2],
    me_cell: i32,
    me_ap: i64,
    me_mp: i64,
    me_life: i64,
    monster_cell: i32,
    monster_life: i64,
    started: bool,
    pending_move: Option<(u32, i32, i64)>,
}

pub const MONSTER_FIGHTER: i64 = -100;
pub const FIGHT_AP: i64 = 6;
pub const FIGHT_MP: i64 = 3;
pub const MONSTER_LIFE: i64 = 20;
/// Item model each won fight leaves in the bag (one at a time).
pub const FIGHT_LOOT: u32 = 9;
/// Animation number the fake server sends with every spell cast (the synthetic pack has `feiticos/900`).
pub const SPELL_ANIMATION: u32 = 900;

/// State of the game connection.
struct Session {
    me: Option<i64>,
    pending: Option<(u32, i32, u8)>,
    next_action: u32,
    group: (u32, i32),
    rng: u64,
    last_stroll: Instant,
    fight: Option<FakeFight>,
    sheet: Sheet,
    /// The object being gathered (cell) and the ones already spent, by map and cell.
    gathering: Option<u16>,
    spent: HashSet<(u32, u16)>,
}

/// The character sheet of the fake server (made-up rules: one capital point per stat point, as many spell points as
/// the level the spell is at, six levels).
struct Sheet {
    capital: i64,
    spell_points: i64,
    kamas: i64,
    /// Whether the shop of the fake merchant is open.
    shopping: bool,
    me: i64,
    name: String,
    /// The character starts in a guild with one old member, never connected.
    in_guild: bool,
    guild_old_member: bool,
    guild_neighbor: bool,
    in_party: bool,
    sitting: bool,
    /// Friends of the account (one from the start, never connected).
    friends: Vec<FriendEntry>,
    /// The bank of the account, and whether it is open.
    bank: Vec<CarriedItem>,
    bank_kamas: i64,
    banking: bool,
    /// The trade with the fake neighbor: what the character put in it (item, quantity), its kamas, and whether it
    /// confirmed.
    trade: Option<FakeTrade>,
    /// The open workbench: what was put on it (item, quantity).
    crafting: Option<Vec<(u32, u32)>>,
    job_xp: i64,
    /// Points put in strength, vitality, wisdom, chance, agility, intelligence (the order of their numbers).
    traits: [i64; 6],
    spells: Vec<LearnedSpell>,
    items: Vec<CarriedItem>,
}

/// What the character put in the trade (item, quantity), its kamas, and whether it confirmed.
type FakeTrade = (Vec<(u32, u32)>, i64, bool);

/// Item model of the fake bag that is not in the items lang (a thing to use).
pub const FAKE_POTION_MODEL: u32 = 999;

impl Sheet {
    fn new() -> Self {
        Sheet {
            capital: 5,
            spell_points: 3,
            kamas: 100,
            shopping: false,
            me: 0,
            name: String::new(),
            in_guild: true,
            guild_old_member: true,
            guild_neighbor: false,
            in_party: false,
            sitting: false,
            friends: vec![FriendEntry { nickname: "amigo-velho".into(), details: String::new() }],
            bank: vec![CarriedItem { id: 500, model: 101, quantity: 2, position: None, effects: String::new() }],
            bank_kamas: FAKE_BANK_KAMAS,
            banking: false,
            trade: None,
            crafting: None,
            job_xp: 140,
            traits: [0; 6],
            spells: vec![
                LearnedSpell { id: 1, level: 1, position: "1".into() },
                LearnedSpell { id: 2, level: 1, position: "2".into() },
            ],
            items: vec![
                CarriedItem { id: 1, model: 100, quantity: 1, position: None, effects: String::new() },
                CarriedItem { id: 2, model: FAKE_POTION_MODEL, quantity: 3, position: None, effects: String::new() },
            ],
        }
    }

    fn guild_members(&self) -> Vec<GuildMember> {
        let member = |id: i64, name: &str, level: u32, rank: u32, on: u8| {
            GuildMember::read(&format!("{id};{name};{level};10;{rank};0;0;1;{on};0;0"))
        };
        let mut v = vec![member(self.me, &self.name, 1, 1, 1)];
        if self.guild_old_member {
            v.push(member(801, FAKE_GUILD_MEMBER, 30, 2, 0));
        }
        if self.guild_neighbor {
            v.push(member(NEIGHBOR_ID, NEIGHBOR_NAME, 5, 0, 1));
        }
        v.into_iter().flatten().collect()
    }

    fn stats(&self) -> S {
        let mut s = Stats::minimal((55, 55), 6, 3, self.kamas);
        s.groups[2] = self.capital.to_string();
        s.groups[3] = self.spell_points.to_string();
        for (i, t) in self.traits.iter().enumerate() {
            s.groups[11 + i] = format!("{t},0,0,0");
        }
        S::Stats(s)
    }

    /// The character messages (`AB`, `SB`, `SM`, `OM`, `Od`, `OU`). False when the message is not one of them.
    fn message(&mut self, p: &mut Peer, msg: &C) -> bool {
        match msg {
            C::BoostStat(b) => {
                if self.capital > 0 {
                    self.capital -= 1;
                    self.traits[usize::from(b.number() - 10)] += 1;
                }
                p.sends(&self.stats());
            }
            C::BoostSpell(id) => {
                let points = self.spell_points;
                match self.spells.iter_mut().find(|s| s.id == *id) {
                    Some(s) if s.level < 6 && points >= i64::from(s.level) => {
                        self.spell_points -= i64::from(s.level);
                        s.level += 1;
                        let (spell, level) = (s.id, s.level);
                        p.sends(&S::SpellUpgraded { spell, level });
                        p.sends(&self.stats());
                    }
                    _ => p.sends(&S::SpellUpgradeRefused),
                }
            }
            C::MoveSpell { spell, position } => {
                if self.spells.iter().any(|s| s.id == *spell) {
                    p.sends(&S::SpellMoved { spell: *spell, position: *position });
                }
            }
            C::MoveItem { id, position, .. } => {
                let target = u8::try_from(*position).ok();
                if !self.items.iter().any(|i| i.id == *id) {
                    return true;
                }
                // whatever was worn there goes back to the bag
                for i in self.items.iter_mut().filter(|i| target.is_some() && i.position == target && i.id != *id) {
                    i.position = None;
                    p.sends(&S::ItemMoved { id: i.id, position: None });
                }
                if let Some(i) = self.items.iter_mut().find(|i| i.id == *id) {
                    i.position = target;
                    p.sends(&S::ItemMoved { id: *id, position: target });
                }
                p.sends(&self.stats());
            }
            // the fake quest book: quest 1 at its first step (one objective done, one to do), quest 2 finished
            C::QuestList => p.sends(&S::QuestList(vec![
                QuestEntry { id: 1, finished: false, rest: ";0;0".into() },
                QuestEntry { id: 2, finished: true, rest: ";0;0".into() },
            ])),
            C::QuestSteps(1) => p.sends(&S::QuestStatus(QuestStatus {
                quest: 1,
                flags: "0;0".into(),
                step: 1,
                objectives: vec![(1, true), (2, false)],
                rest: vec![String::new(), String::new()],
            })),
            C::ExchangeRequest { kind: 0, target } if *target == MERCHANT_ID => {
                self.shopping = true;
                p.sends(&S::ExchangeStarted { kind: 0, target: Some(*target) });
                let offers = FAKE_SHOP.iter().map(|(model, price)| ShopOffer {
                    model: *model,
                    effects: String::new(),
                    currency: None,
                    price: *price,
                    rest: ";".into(),
                });
                p.sends(&S::ShopOffers(offers.collect()));
            }
            C::ExchangeRequest { kind: 1, target } if *target == NEIGHBOR_ID => {
                self.trade = Some((Vec::new(), 0, false));
                p.sends(&S::ExchangeAsked { from: self.me, to: NEIGHBOR_ID, kind: 1 });
                p.sends(&S::ExchangeStarted { kind: 1, target: None });
                p.sends(&S::TradeKamas { mine: false, kamas: NEIGHBOR_KAMAS });
                let sword = TradeItem { add: true, item: 9001, quantity: 1, model: Some(101), effects: String::new() };
                p.sends(&S::TradeItem { mine: false, item: sword });
            }
            C::ExchangeRequest { .. } => p.sends(&S::ExchangeRefused("E".into())),
            C::TradeItem { add, item, quantity } if self.crafting.is_some() => {
                let have = self.items.iter().find(|i| i.id == *item && i.position.is_none()).map_or(0, |i| i.quantity);
                let put = self.crafting.as_mut().unwrap();
                let now = put.iter().find(|(i, _)| i == item).map_or(0, |(_, q)| *q);
                let total = if *add { (now + quantity).min(have) } else { now.saturating_sub(*quantity) };
                // a new ingredient needs a free slot
                if now == 0 && (total == 0 || put.len() >= CRAFT_SLOTS as usize) {
                    return true;
                }
                put.retain(|(i, _)| i != item);
                if total > 0 {
                    put.push((*item, total));
                }
                let item =
                    TradeItem { add: total > 0, item: *item, quantity: total, model: None, effects: String::new() };
                p.sends(&S::TradeItem { mine: true, item });
            }
            C::TradeReady if self.crafting.is_some() => {
                use retro_protocol::inventory::CraftResult;
                let put = self.crafting.replace(Vec::new()).unwrap_or_default();
                let ((model, quantity), made) = CRAFT_RECIPE;
                let fits = match put.as_slice() {
                    [(item, q)] => *q == quantity && self.items.iter().any(|i| i.id == *item && i.model == model),
                    _ => false,
                };
                if !fits {
                    self.crafting = Some(put);
                    p.sends(&S::CraftResult(CraftResult::Impossible));
                    return true;
                }
                self.take(p, put[0].0, quantity, false);
                self.gain(p, made, 1);
                let id = self.items.iter().find(|i| i.model == made && i.position.is_none()).map_or(0, |i| i.id);
                let shown = TradeItem { add: true, item: id, quantity: 1, model: Some(made), effects: String::new() };
                p.sends(&S::TradeItem { mine: false, item: shown });
                p.sends(&S::CraftResult(CraftResult::Made(made)));
                self.job_xp += CRAFT_XP;
                p.sends(&self.job_progress());
            }
            C::TradeItem { add, item, quantity } if self.trade.is_some() => {
                let have = self.items.iter().find(|i| i.id == *item && i.position.is_none()).map_or(0, |i| i.quantity);
                let (offered, _, ready) = self.trade.as_mut().unwrap();
                let now = offered.iter().find(|(i, _)| i == item).map_or(0, |(_, q)| *q);
                let total = if *add { (now + quantity).min(have) } else { now.saturating_sub(*quantity) };
                offered.retain(|(i, _)| i != item);
                if total > 0 {
                    offered.push((*item, total));
                }
                *ready = false;
                // any change takes back both confirmations
                p.sends(&S::TradeReady { ready: false, player: self.me });
                p.sends(&S::TradeReady { ready: false, player: NEIGHBOR_ID });
                let moved =
                    TradeItem { add: total > 0, item: *item, quantity: total, model: None, effects: String::new() };
                p.sends(&S::TradeItem { mine: true, item: moved });
            }
            C::TradeKamas(k) if self.trade.is_some() => {
                let k = (*k).clamp(0, self.kamas);
                if let Some(t) = &mut self.trade {
                    t.1 = k;
                    t.2 = false;
                }
                p.sends(&S::TradeKamas { mine: true, kamas: k });
            }
            // the guild: general numbers, members, taking the old member out, leaving, and inviting the neighbor (who
            // accepts at once)
            C::GuildInfo('G') if self.in_guild => {
                p.sends(&S::GuildGeneral { valid: false, level: 2, experience: (1000, 1300, 2000) });
            }
            C::GuildInfo('M') if self.in_guild => p.sends(&S::GuildMembers(self.guild_members())),
            C::GuildKick(name) if self.in_guild && (*name == self.name || *name == FAKE_GUILD_MEMBER) => {
                if *name == self.name {
                    self.in_guild = false;
                } else {
                    self.guild_old_member = false;
                }
                p.sends(&S::GuildKicked { by: self.name.clone(), who: name.clone() });
            }
            C::GuildKick(_) => p.sends(&S::GuildKickRefused("a".into())),
            C::GuildInvite(name) if self.in_guild && name == NEIGHBOR_NAME && !self.guild_neighbor => {
                self.guild_neighbor = true;
                p.sends(&S::GuildInviteSent(name.clone()));
                p.sends(&S::GuildInviteAccepted(format!("a{name}")));
            }
            C::GuildInvite(_) => p.sends(&S::GuildInviteRefused("u".into())),
            // emotes and turning: echoed to the map; sitting twice stands up
            C::UseEmote(e) => {
                self.sitting = *e == 1 && !self.sitting;
                let emote = if *e == 1 && !self.sitting { 0 } else { *e };
                p.sends(&S::EmoteUsed { actor: self.me, emote });
            }
            C::Turn(d) => p.sends(&S::Turned { actor: self.me, direction: *d }),
            // the group: the neighbor accepts every invitation at once; the character leads
            C::PartyInvite(name) if name == NEIGHBOR_NAME && !self.in_party => {
                self.in_party = true;
                p.sends(&S::PartyInvited { from: self.name.clone(), to: name.clone() });
                p.sends(&S::PartyCreated(self.name.clone()));
                p.sends(&S::PartyLeader(self.me));
                let member = |id: i64, name: &str, life: i64, level: u32| {
                    PartyMember::read(&format!("{id};{name};10;-1;-1;-1;,,,,;{life},55;{level};100;100;0")).unwrap()
                };
                let members = vec![member(self.me, &self.name, 55, 1), member(NEIGHBOR_ID, NEIGHBOR_NAME, 40, 5)];
                p.sends(&S::PartyMembers { joined: true, members });
            }
            C::PartyInvite(name) if name == NEIGHBOR_NAME => p.sends(&S::PartyInviteRefused("a".into())),
            C::PartyInvite(_) => p.sends(&S::PartyInviteRefused("n".into())),
            C::PartyLeave(Some(id)) if self.in_party && *id == NEIGHBOR_ID => p.sends(&S::PartyMemberLeft(*id)),
            C::PartyLeave(None) if self.in_party => {
                self.in_party = false;
                p.sends(&S::PartyLeft(String::new()));
            }
            // friends: only the neighbor can be added (it is connected); the enemy list is always empty
            C::FriendList { enemy: false } => {
                p.sends(&S::FriendList { enemy: false, entries: self.friends.clone() });
            }
            C::FriendList { enemy: true } => p.sends(&S::FriendList { enemy: true, entries: vec![] }),
            C::FriendAdd { enemy: false, name } if name == NEIGHBOR_NAME => {
                if self.friends.iter().any(|f| f.nickname == NEIGHBOR_NICKNAME) {
                    p.sends(&S::FriendAddRefused { enemy: false, reason: "a".into() });
                } else {
                    let entry = FriendEntry {
                        nickname: NEIGHBOR_NICKNAME.into(),
                        details: format!("?;{NEIGHBOR_NAME};5;0;1;0;10"),
                    };
                    self.friends.push(entry.clone());
                    p.sends(&S::FriendAdded { enemy: false, entry });
                }
            }
            C::FriendAdd { enemy, .. } => p.sends(&S::FriendAddRefused { enemy: *enemy, reason: "f".into() }),
            C::FriendRemove { enemy, nickname } => {
                if !*enemy {
                    self.friends.retain(|f| f.nickname != *nickname);
                }
                p.sends(&S::FriendRemoved { enemy: *enemy });
            }
            // the bank: things of the same model pile up on each side
            C::TradeItem { add: true, item, quantity } if self.banking => {
                let Some(mine) = self.items.iter().find(|i| i.id == *item && i.position.is_none()).cloned() else {
                    return true;
                };
                let moved = (*quantity).min(mine.quantity);
                self.take(p, *item, moved, false);
                let next = self.bank.iter().map(|i| i.id).max().unwrap_or(500) + 1;
                let stored = match self.bank.iter_mut().find(|i| i.model == mine.model) {
                    Some(b) => {
                        b.quantity += moved;
                        b.clone()
                    }
                    None => {
                        let b = CarriedItem { id: next, quantity: moved, ..mine };
                        self.bank.push(b.clone());
                        b
                    }
                };
                p.sends(&S::BankItem(TradeItem {
                    add: true,
                    item: stored.id,
                    quantity: stored.quantity,
                    model: Some(stored.model),
                    effects: String::new(),
                }));
            }
            C::TradeItem { add: false, item, quantity } if self.banking => {
                let Some(k) = self.bank.iter().position(|i| i.id == *item) else { return true };
                let moved = (*quantity).min(self.bank[k].quantity);
                let model = self.bank[k].model;
                self.bank[k].quantity -= moved;
                let left = self.bank[k].quantity;
                if left == 0 {
                    self.bank.remove(k);
                }
                let change = TradeItem {
                    add: left > 0,
                    item: *item,
                    quantity: left,
                    model: Some(model),
                    effects: String::new(),
                };
                p.sends(&S::BankItem(change));
                match self.items.iter_mut().find(|i| i.model == model && i.position.is_none()) {
                    Some(i) => {
                        i.quantity += moved;
                        p.sends(&S::ItemQuantity { id: i.id, quantity: i.quantity });
                    }
                    None => {
                        let id = self.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
                        let i = CarriedItem { id, model, quantity: moved, position: None, effects: String::new() };
                        self.items.push(i.clone());
                        p.sends(&S::ItemsAdded(vec![i]));
                    }
                }
            }
            C::TradeKamas(k) if self.banking => {
                // positive puts kamas in the bank, negative takes them out; never more than there is
                let moved = if *k >= 0 { (*k).min(self.kamas) } else { -((-*k).min(self.bank_kamas)) };
                self.kamas -= moved;
                self.bank_kamas += moved;
                p.sends(&self.stats());
                p.sends(&S::BankKamas(self.bank_kamas));
            }
            C::TradeReady if self.trade.is_some() => {
                let (offered, kamas, ready) = self.trade.clone().unwrap();
                if ready {
                    self.trade = Some((offered, kamas, false));
                    p.sends(&S::TradeReady { ready: false, player: self.me });
                    return true;
                }
                // the neighbor confirms too and the trade happens
                p.sends(&S::TradeReady { ready: true, player: self.me });
                p.sends(&S::TradeReady { ready: true, player: NEIGHBOR_ID });
                for (item, quantity) in offered {
                    self.take(p, item, quantity, false);
                }
                let id = self.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
                let sword = CarriedItem { id, model: 101, quantity: 1, position: None, effects: String::new() };
                self.items.push(sword.clone());
                p.sends(&S::ItemsAdded(vec![sword]));
                self.kamas += NEIGHBOR_KAMAS - kamas;
                p.sends(&self.stats());
                self.trade = None;
                p.sends(&S::ExchangeEnded("a".into()));
            }
            C::ShopBuy { model, quantity } if self.shopping => {
                let price = FAKE_SHOP.iter().find(|(m, _)| m == model).map(|(_, p)| *p * i64::from(*quantity));
                match price {
                    Some(total) if total <= self.kamas && *quantity > 0 => {
                        self.kamas -= total;
                        let id = self.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
                        let item = CarriedItem {
                            id,
                            model: *model,
                            quantity: *quantity,
                            position: None,
                            effects: String::new(),
                        };
                        self.items.push(item.clone());
                        p.sends(&S::ItemsAdded(vec![item]));
                        p.sends(&self.stats());
                        p.sends(&S::BuyAccepted);
                    }
                    _ => p.sends(&S::BuyRefused),
                }
            }
            C::ShopSell { item, quantity } if self.shopping => {
                match self.items.iter().find(|i| i.id == *item && i.position.is_none()).map(|i| i.quantity) {
                    Some(have) if *quantity > 0 => {
                        let sold = (*quantity).min(have);
                        self.kamas += i64::from(sold);
                        self.take(p, *item, sold, false);
                        p.sends(&self.stats());
                        p.sends(&S::SellAccepted);
                    }
                    _ => p.sends(&S::SellRefused),
                }
            }
            C::ExchangeLeave => {
                self.shopping = false;
                self.banking = false;
                self.crafting = None;
                self.trade = None;
                p.sends(&S::ExchangeEnded(String::new()));
            }
            C::DestroyItem { id, quantity } => self.take(p, *id, *quantity, true),
            C::UseItem(id) => self.take(p, *id, 1, false),
            _ => return false,
        }
        true
    }

    fn job_progress(&self) -> S {
        S::JobProgress(vec![JobProgress { job: 2, level: 3, experience: (100, self.job_xp, 200) }])
    }

    /// Gives `quantity` of an item model: more of the pile in the bag, or a new pile.
    fn gain(&mut self, p: &mut Peer, model: u32, quantity: u32) {
        if let Some(i) = self.items.iter_mut().find(|i| i.model == model && i.position.is_none()) {
            i.quantity += quantity;
            p.sends(&S::ItemQuantity { id: i.id, quantity: i.quantity });
        } else {
            let id = self.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
            let item = CarriedItem { id, model, quantity, position: None, effects: String::new() };
            self.items.push(item.clone());
            p.sends(&S::ItemsAdded(vec![item]));
        }
        p.sends(&S::Pods { used: 10, max: 1000 });
    }

    /// Takes `quantity` of an item away (destroyed or used up). A worn item is not destroyed.
    fn take(&mut self, p: &mut Peer, id: u32, quantity: u32, destroying: bool) {
        let Some(k) = self.items.iter().position(|i| i.id == id) else { return };
        if destroying && self.items[k].position.is_some() {
            p.sends(&S::ItemDestroyRefused);
            return;
        }
        if quantity >= self.items[k].quantity {
            self.items.remove(k);
            p.sends(&S::ItemRemoved(id));
        } else {
            self.items[k].quantity -= quantity;
            p.sends(&S::ItemQuantity { id, quantity: self.items[k].quantity });
        }
        p.sends(&S::Pods { used: 10, max: 1000 });
    }
}

fn list(m: &World) -> S {
    S::CharacterList { subscription_ms: 0, characters: m.characters.iter().map(summary).collect() }
}

fn game_side(mut p: Peer, cfg: &WorldConfig, world: &Arc<Mutex<World>>) {
    p.sends(&S::GameHello);
    let map2 = synthetic::MAPS[1];
    let mut s = Session {
        me: None,
        pending: None,
        next_action: 0,
        group: (map2, synthetic::maps()[1].input + 2),
        rng: 7,
        last_stroll: Instant::now(),
        fight: None,
        sheet: Sheet::new(),
        gathering: None,
        spent: HashSet::new(),
    };
    loop {
        let l = match p.read(Duration::from_millis(200)) {
            ReadResult::Line(l) => l,
            ReadResult::Nothing => {
                stroll(&mut p, cfg, world, &mut s);
                continue;
            }
            ReadResult::Closed => return,
        };
        let Ok(mut m) = world.lock() else { return };
        let Ok(msg) = C::read(&l, ClientPhase::Normal) else { continue };
        if s.fight.is_some() {
            let me = s.me.unwrap_or_default();
            let map = s.group.0;
            if fight_message(&mut p, &mut s, &m, me, map, &msg) {
                continue;
            }
        }
        match msg {
            C::SendTicket(b) if b.0 == TICKET => p.sends(&S::TicketAccepted("0".into())),
            C::SendTicket(_) => p.sends(&S::TicketRefused),
            C::RequestRegionalVersion => p.sends(&S::RegionalVersion("0".into())),
            C::RequestCharacters => p.sends(&list(&m)),
            C::CreateCharacter { name, breed, gender, colors } => {
                if m.characters.iter().any(|x| x.name == name) {
                    p.sends(&S::CreationRefused(CreationRefusal::NameTaken));
                } else if name.len() < 2 || !(1..=2).contains(&breed.0) {
                    p.sends(&S::CreationRefused(CreationRefusal::Failed));
                } else {
                    new_character(&mut m, &name, breed.0, gender, colors);
                    p.sends(&S::CreationAccepted);
                    p.sends(&list(&m));
                }
            }
            C::SelectCharacter(id) => match m.characters.iter().find(|x| x.id == id.0) {
                Some(x) => {
                    s.me = Some(x.id);
                    s.sheet.me = x.id;
                    s.sheet.name = x.name.clone();
                    p.sends(&S::SelectedCharacter(SelectedCharacter {
                        id,
                        name: x.name.clone(),
                        level: 1,
                        breed: i32::from(x.breed),
                        gender: x.gender.number(),
                        sprite: SpriteId(synthetic::AVATAR_SPRITE),
                        colors: x.colors,
                        inventory: CarriedItem::write_list(&s.sheet.items),
                    }))
                }
                None => p.sends(&S::SelectionRefused),
            },
            C::CreateGame(_) => {
                let Some(x) = s.me.and_then(|e| m.characters.iter().find(|x| x.id == e)) else { continue };
                p.sends(&S::GameCreated { state: 1, name: x.name.clone() });
                p.sends(&s.sheet.stats());
                p.sends(&S::Spells(s.sheet.spells.clone()));
                if s.sheet.in_guild {
                    p.sends(&S::GuildJoined { name: FAKE_GUILD.into(), rest: "1|0|1|16777215|1".into() });
                }
                // one job: a gathering skill (one to three blocks in four seconds) and a crafting one (two slots, 80%)
                p.sends(&S::JobSkills(vec![JobSkills {
                    job: 2,
                    skills: vec![
                        JobSkill { skill: 6, params: [1, 3, 0, 4000] },
                        JobSkill { skill: 7, params: [2, 0, 0, 80] },
                    ],
                }]));
                p.sends(&S::JobProgress(vec![JobProgress { job: 2, level: 3, experience: (100, 140, 200) }]));
                p.sends(&S::Pods { used: 10, max: 1000 });
                let map = x.map;
                p.sends(&map_data(map));
            }
            C::RequestMapContent => {
                let Some(x) = s.me.and_then(|e| m.characters.iter().find(|x| x.id == e)) else { continue };
                let mut actors = vec![ActorChange::Enter(actor_from(x))];
                if x.map == synthetic::MAPS[0] {
                    let c = synthetic::maps()[0].input - 2;
                    actors.push(ActorChange::Enter(Actor::npc(
                        NPC_ID,
                        1,
                        CellId(c as u16),
                        1,
                        SpriteId(synthetic::NPC_SPRITE),
                    )));
                    actors.push(ActorChange::Enter(Actor::npc(
                        MERCHANT_ID,
                        2,
                        CellId((c - 2) as u16),
                        1,
                        SpriteId(synthetic::NPC_SPRITE),
                    )));
                    actors.push(ActorChange::Enter(Actor::npc(
                        BANKER_ID,
                        3,
                        CellId((c - 6) as u16),
                        1,
                        SpriteId(synthetic::NPC_SPRITE),
                    )));
                    actors.push(ActorChange::Enter(Actor::character(
                        NEIGHBOR_ID,
                        NEIGHBOR_NAME,
                        1,
                        0,
                        CellId((c - 4) as u16),
                        1,
                        SpriteId(synthetic::AVATAR_SPRITE),
                        [Color::NONE; 3],
                        &[],
                    )));
                }
                if x.map == s.group.0 {
                    actors.push(ActorChange::Enter(Actor::monster_group(
                        GROUP_ID,
                        CellId(s.group.1 as u16),
                        3,
                        &[(1, SpriteId(synthetic::MONSTER_SPRITE), 2)],
                    )));
                }
                p.sends(&S::MapActors(actors));
                p.sends(&S::FightsOnMap(0));
                p.sends(&S::MapComplete);
            }
            C::RequestMove(path) => {
                let Some(me) = s.me else { continue };
                let Some(x) = m.characters.iter().find(|x| x.id == me) else { continue };
                let Some((map, grid)) = m.maps.get(&x.map) else { continue };
                let stopped: HashSet<i32> = map.exits.keys().copied().collect();
                let (end, path) = match check(grid, x.cell, &path, &stopped) {
                    PathCheck::Refused | PathCheck::Stopped { steps: 0, .. } => {
                        p.sends(&S::ActionRefused);
                        continue;
                    }
                    PathCheck::Accepted { path, .. } => (path.destination().map_or(x.cell, |c| i32::from(c.0)), path),
                    PathCheck::Stopped { cell, path, .. } => (cell, path),
                    PathCheck::Invalid => {
                        let stopped = format!(
                            "{}{}",
                            retro_protocol::path::ALPHABET[x.direction as usize] as char,
                            encode_cell(CellId(x.cell as u16))
                        );
                        (x.cell, MovePath::read(&stopped).unwrap_or_default())
                    }
                };
                let direction = path.0.last().map_or(x.direction, |p| p.direction.number());
                let id = s.next_action;
                s.next_action += 1;
                s.pending = Some((id, end, direction));
                let text = format!("a{}{}", encode_cell(CellId(x.cell as u16)), path);
                p.sends(&S::Movement { action: id, actor: me, path: MovePath::read(&text).unwrap_or_default() });
            }
            C::UseSkill { cell, skill } => {
                use retro_protocol::map::{object_state, InteractiveState, SkillUse, ACTION_SKILL_USE};
                let Some(me) = s.me else { continue };
                let Some(x) = m.characters.iter().find(|x| x.id == me) else { continue };
                let Some((map, grid)) = m.maps.get(&x.map) else { continue };
                let tree =
                    map.plain.cells.get(usize::from(cell.0)).is_some_and(|c| c.fields().object2 == GATHER_GRAPHIC);
                let near = grid.distance(x.cell, i32::from(cell.0)) <= 1;
                let bench =
                    map.plain.cells.get(usize::from(cell.0)).is_some_and(|c| c.fields().object2 == CRAFT_GRAPHIC);
                if skill == CRAFT_SKILL && bench && near && s.gathering.is_none() {
                    s.sheet.crafting = Some(Vec::new());
                    p.sends(&S::CraftStarted {
                        kind: retro_protocol::inventory::EXCHANGE_CRAFT,
                        slots: CRAFT_SLOTS,
                        skill,
                    });
                    continue;
                }
                // like the real server, a request that cannot be served gets no answer
                if skill != GATHER_SKILL
                    || !tree
                    || !near
                    || s.gathering.is_some()
                    || s.spent.contains(&(x.map, cell.0))
                {
                    continue;
                }
                s.gathering = Some(cell.0);
                p.sends(&S::MapObjects(vec![InteractiveState {
                    cell,
                    state: object_state::LOCKED,
                    interactive: Some(false),
                }]));
                let u = SkillUse { actor: me, cell, duration_ms: GATHER_MS, animation: None };
                p.sends(&S::GameAction { action: Some(0), kind: ACTION_SKILL_USE, fields: u.fields() });
            }
            C::ActionFinished(_) if s.pending.is_none() && s.gathering.is_some() => {
                use retro_protocol::map::{object_state, InteractiveState};
                let Some(me) = s.me else { continue };
                let Some(x) = m.characters.iter().find(|x| x.id == me) else { continue };
                let Some(cell) = s.gathering.take() else { continue };
                s.spent.insert((x.map, cell));
                let (model, quantity) = GATHER_REWARD;
                s.sheet.gain(&mut p, model, quantity);
                p.sends(&S::QuantityGained { actor: me, quantity });
                s.sheet.job_xp += GATHER_XP;
                p.sends(&s.sheet.job_progress());
                for state in [object_state::IN_USE, object_state::NOT_READY] {
                    p.sends(&S::MapObjects(vec![InteractiveState {
                        cell: CellId(cell),
                        state,
                        interactive: Some(false),
                    }]));
                }
            }
            C::ActionFinished(id) => {
                let Some((pid, end, dir)) = s.pending.take() else { continue };
                if pid != id {
                    continue;
                }
                let Some(me) = s.me else { continue };
                let Some(x) = m.characters.iter_mut().find(|x| x.id == me) else { continue };
                x.cell = end;
                x.direction = dir;
                let current_map = x.map;
                let out = m.maps.get(&current_map).and_then(|(ms, _)| ms.exits.get(&end).copied());
                let near_group = current_map == s.group.0
                    && m.maps.get(&current_map).is_some_and(|(_, g)| g.distance(end, s.group.1) <= 1);
                if near_group && out.is_none() {
                    start_fight(&mut p, &mut s, &m, me, end);
                    continue;
                }
                if let Some((new_map, arrival)) = out {
                    if let Some(x) = m.characters.iter_mut().find(|x| x.id == me) {
                        x.map = new_map;
                        x.cell = arrival;
                    }
                    p.sends(&S::MapActors(vec![ActorChange::Leave(me)]));
                    p.sends(&map_data(new_map));
                }
            }
            C::ActionInterrupted { cell, .. } => {
                s.pending = None;
                if let Some(x) = s.me.and_then(|e| m.characters.iter_mut().find(|x| x.id == e)) {
                    x.cell = i32::from(cell.0);
                }
            }
            C::Speak { text, .. } => {
                let Some(x) = s.me.and_then(|e| m.characters.iter().find(|x| x.id == e)) else { continue };
                p.sends(&S::Chat(ChatMessage {
                    channel: String::new(),
                    id: x.id,
                    name: x.name.clone(),
                    text,
                    extra: vec![],
                }));
            }
            // the fake NPC: question 1 with the name of the character and two answers; the first leads to question 2
            // (no answers), the second one ends the dialog
            C::DialogStart(id) if id == NPC_ID => {
                let name = s.me.and_then(|e| m.characters.iter().find(|x| x.id == e)).map(|x| x.name.clone());
                p.sends(&S::DialogStarted(id));
                p.sends(&S::DialogQuestion { question: 1, params: name.into_iter().collect(), answers: vec![1, 2] });
            }
            C::DialogStart(id) if id == BANKER_ID => {
                p.sends(&S::DialogStarted(id));
                p.sends(&S::DialogQuestion { question: 3, params: vec![], answers: vec![3] });
            }
            C::DialogStart(_) => p.sends(&S::DialogRefused),
            C::DialogAnswer { question: 3, answer: 3 } => {
                // the dialog closes and the bank opens
                p.sends(&S::DialogEnded);
                s.sheet.banking = true;
                p.sends(&S::ExchangeStarted { kind: 5, target: None });
                p.sends(&S::BankContents { items: s.sheet.bank.clone(), kamas: s.sheet.bank_kamas });
            }
            C::DialogAnswer { question: 1, answer: 1 } => {
                p.sends(&S::DialogQuestion { question: 2, params: vec![], answers: vec![] });
            }
            C::DialogAnswer { .. } | C::DialogEnd => p.sends(&S::DialogEnded),
            C::Ping => p.sends_text("pong"),
            other => {
                s.sheet.message(&mut p, &other);
            }
        }
    }
}

fn turn_states(f: &FakeFight, me: i64) -> S {
    let alive = |id, life, ap, mp, cell: i32, max| FighterTurnState::Alive {
        id,
        life,
        ap,
        mp,
        cell: Some(CellId(cell as u16)),
        max_life: max,
    };
    let monster = if f.monster_life > 0 {
        alive(MONSTER_FIGHTER, f.monster_life, 4, 2, f.monster_cell, MONSTER_LIFE)
    } else {
        FighterTurnState::Dead(MONSTER_FIGHTER)
    };
    S::FighterStates(vec![alive(me, f.me_life, f.me_ap, f.me_mp, f.me_cell, 55), monster])
}

/// Walkable cells around `c`, nearest first (placement cells).
fn places_near(g: &Grid, c: i32, n: usize, taken: &[i32]) -> Vec<i32> {
    let mut v: Vec<i32> =
        (0..g.count() as i32).filter(|&x| g.walkable(x, true) && !g.on_edge(x) && !taken.contains(&x)).collect();
    v.sort_by_key(|&x| (g.distance(c, x), x));
    v.truncate(n);
    v
}

fn start_fight(p: &mut Peer, s: &mut Session, w: &World, me: i64, my_cell: i32) {
    let Some((_, g)) = w.maps.get(&s.group.0) else { return };
    let team0 = places_near(g, my_cell, 3, &[]);
    let team1 = places_near(g, s.group.1, 3, &team0);
    let (Some(&a), Some(&b)) = (team0.first(), team1.first()) else { return };
    let Some(x) = w.characters.iter().find(|x| x.id == me) else { return };
    p.sends(&S::FightJoined(FightJoin {
        state: 2,
        cancel_button: true,
        duel: false,
        spectator: false,
        time_ms: 0,
        kind: 4,
    }));
    let code = |v: &Vec<i32>| v.iter().map(|c| CellId(*c as u16)).collect::<Vec<_>>();
    p.sends(&S::FightPlaces(FightPlaces { teams: [code(&team0), code(&team1)], my_team: 0 }));
    let mut fighter = actor_from(x);
    fighter = Actor::read(&fighter.write().replacen(&format!("{};", x.cell), &format!("{a};"), 1));
    let monster = Actor::read(&format!(
        "{b};1;0;{MONSTER_FIGHTER};1;-2;{}^100;1;-1;-1;-1;0,0,0,0;{MONSTER_LIFE};4;2;0;0;0;0;0;0;0;1",
        synthetic::MONSTER_SPRITE
    ));
    p.sends(&S::MapActors(vec![
        ActorChange::Leave(GROUP_ID),
        ActorChange::Enter(fighter),
        ActorChange::Enter(monster),
    ]));
    p.sends(&S::FightCells(vec![(me, CellId(a as u16)), (MONSTER_FIGHTER, CellId(b as u16))]));
    s.fight = Some(FakeFight {
        places: [team0, team1],
        me_cell: a,
        me_ap: FIGHT_AP,
        me_mp: FIGHT_MP,
        me_life: 55,
        monster_cell: b,
        monster_life: MONSTER_LIFE,
        started: false,
        pending_move: None,
    });
}

fn start_my_turn(p: &mut Peer, f: &mut FakeFight, me: i64) {
    f.me_ap = FIGHT_AP;
    f.me_mp = FIGHT_MP;
    p.sends(&turn_states(f, me));
    p.sends(&S::TurnStarted { id: me, time_ms: 30000 });
}

/// Fight messages from the client; returns whether the message was handled.
fn fight_message(p: &mut Peer, s: &mut Session, w: &World, me: i64, map: u32, msg: &C) -> bool {
    let Some(f) = s.fight.as_mut() else { return false };
    let Some((_, g)) = w.maps.get(&map) else { return false };
    match msg {
        C::Place(c) if !f.started => {
            let c = i32::from(c.0);
            if f.places[0].contains(&c) && c != f.monster_cell {
                f.me_cell = c;
                p.sends(&S::FightCells(vec![(me, CellId(c as u16))]));
            }
        }
        C::Ready(true) if !f.started => {
            f.started = true;
            p.sends(&S::FighterReady { ready: true, id: me });
            p.sends(&S::FighterReady { ready: true, id: MONSTER_FIGHTER });
            p.sends(&S::FightStarted);
            p.sends(&S::TurnOrder(vec![me, MONSTER_FIGHTER]));
            start_my_turn(p, f, me);
        }
        C::RequestMove(path) if f.started => {
            let cells = expand(g, f.me_cell, path, true).unwrap_or_default();
            let ok = !cells.is_empty()
                && cells.len() as i64 <= f.me_mp
                && cells.iter().all(|c| g.walkable(*c, true) && *c != f.monster_cell);
            if !ok {
                p.sends(&S::ActionRefused);
                return true;
            }
            let end = *cells.last().unwrap_or(&f.me_cell);
            let id = s.next_action;
            s.next_action += 1;
            let text = format!("a{}{}", encode_cell(CellId(f.me_cell as u16)), path);
            p.sends(&S::Movement { action: id, actor: me, path: MovePath::read(&text).unwrap_or_default() });
            let (kind, fields) = FightAction::Mp { target: me, delta: -(cells.len() as i64) }.write();
            p.sends(&S::GameAction { action: None, kind, fields });
            f.pending_move = Some((id, end, cells.len() as i64));
        }
        C::ActionFinished(id) if f.started => {
            if let Some((pid, end, n)) = f.pending_move.take() {
                if pid == *id {
                    f.me_cell = end;
                    f.me_mp -= n;
                }
            }
        }
        C::CastSpell { spell, cell } if f.started => {
            let c = i32::from(cell.0);
            let d = g.distance(f.me_cell, c);
            if f.me_ap < 3 || !(1..=6).contains(&d) {
                p.sends(&S::ActionRefused);
                return true;
            }
            f.me_ap -= 3;
            let cast = FightAction::SpellCast {
                caster: me,
                spell: *spell,
                cell: *cell,
                animation: SPELL_ANIMATION,
                level: 1,
                critical: false,
                infos: String::new(),
            };
            for a in [cast, FightAction::Ap { target: me, delta: -3 }] {
                let (kind, fields) = a.write();
                p.sends(&S::GameAction { action: None, kind, fields });
            }
            if c == f.monster_cell && f.monster_life > 0 {
                f.monster_life = (f.monster_life - 10).max(0);
                let (kind, fields) = FightAction::Life { source: me, target: MONSTER_FIGHTER, delta: -10 }.write();
                p.sends(&S::GameAction { action: None, kind, fields });
                if f.monster_life == 0 {
                    p.sends(&turn_states(f, me));
                    p.sends(&S::FightEnded {
                        duration_ms: Some(1000),
                        raw: format!("1000|{me}|0|2;{me};Arco;1;0;0;0;0;0;;;;0|"),
                    });
                    // like the reference server, the map comes back only when the client creates the game again
                    // (`GC`) after the end; the winner gets one loot item
                    s.fight = None;
                    s.sheet.gain(p, FIGHT_LOOT, 1);
                }
            }
        }
        C::PassTurn if f.started => {
            p.sends(&S::TurnFinished(me));
            p.sends(&S::TurnStarted { id: MONSTER_FIGHTER, time_ms: 30000 });
            p.sends(&S::TurnFinished(MONSTER_FIGHTER));
            start_my_turn(p, f, me);
        }
        _ => return false,
    }
    true
}

fn map_data(id: u32) -> S {
    S::MapData { map: MapId(id), data: MapDate(synthetic::MAPS_DATE.into()), key: MapKey(MAP_KEY.into()) }
}

/// The monster group walks to a random cell near it, when the player is on the same map.
fn stroll(p: &mut Peer, cfg: &WorldConfig, world: &Arc<Mutex<World>>, s: &mut Session) {
    let Some(interval) = cfg.stroll else { return };
    if s.last_stroll.elapsed() < interval {
        return;
    }
    s.last_stroll = Instant::now();
    let Ok(m) = world.lock() else { return };
    let Some(me) = s.me.and_then(|e| m.characters.iter().find(|x| x.id == e)) else { return };
    if me.map != s.group.0 {
        return;
    }
    let Some((_, grid)) = m.maps.get(&s.group.0) else { return };
    for _ in 0..10 {
        s.rng = s.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let d = ((s.rng >> 33) % 8) as u8;
        let n = 1 + ((s.rng >> 40) % 3) as usize;
        let mut target = s.group.1;
        for _ in 0..n {
            let v = grid.neighbor(target, d, false);
            if v < 0 || !grid.walkable(v, false) {
                break;
            }
            target = v;
        }
        if target == s.group.1 {
            continue;
        }
        let Some(cell) = find_path(grid, s.group.1, target, &PathOptions::default()) else { continue };
        let Some(path) = compress(grid, s.group.1, &cell, false) else { continue };
        let text = format!("a{}{}", encode_cell(CellId(s.group.1 as u16)), path);
        p.sends(&S::Movement { action: 0, actor: GROUP_ID, path: MovePath::read(&text).unwrap_or_default() });
        s.group.1 = target;
        return;
    }
}
