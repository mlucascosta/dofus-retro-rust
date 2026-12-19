//! Helpers shared by the tests of the session modules.

use crate::session::*;
use crate::zaaps::{KnownZaaps, Zaaps};
use retro_game::pathfinding::{compress, find_path, PathOptions};
use retro_game::synthetic;
use retro_protocol::ids::{BreedId, Color, Gender};
use server_common::random::Random;
use server_common::tickets::Grant;

pub(super) const SERVER: ServerId = ServerId(601);

/// What the tests own: the characters, the maps, the NPCs, the dialogs, the places, the tickets, and the start place.
pub(super) struct Realm {
    /// The fights draw a challenge (off by default: the fight tests count on the plain rewards).
    pub(super) challenges: bool,
    pub(super) by_initiative: bool,
    pub(super) characters: Characters,
    pub(super) maps: MapIndex,
    pub(super) npcs: Npcs,
    pub(super) monsters: Monsters,
    pub(super) dialogs: Dialogs,
    pub(super) shops: Shops,
    pub(super) spells: Spells,
    pub(super) places: Places,
    pub(super) presence: Presence,
    pub(super) items: ItemTable,
    pub(super) inventories: Inventories,
    pub(super) fights: Fights,
    pub(super) store: TicketStore,
    pub(super) rng: Random,
    pub(super) start: (u32, i32),
    pub(super) levels: Levels,
    pub(super) boost_costs: crate::boost::BoostCosts,
    pub(super) now: u64,
    pub(super) gathering: Gathering,
    pub(super) gather: GatherTable,
    pub(super) recipes: Recipes,
    pub(super) dungeons: crate::dungeons::Dungeons,
    pub(super) pets: crate::pets::Pets,
    pub(super) paddocks: crate::paddocks::Paddocks,
    pub(super) zaaps: Zaaps,
    pub(super) known_zaaps: KnownZaaps,
    pub(super) banks: crate::bank::Banks,
    pub(super) quest_books: crate::quests::QuestBooks,
    pub(super) clock_ms: u64,
}

impl Realm {
    /// Characters from `text`; maps 1001 and 1002 without grids; the start place is 1001:200.
    pub(super) fn new(text: &str) -> Self {
        Realm {
            characters: Characters::parse(text).unwrap(),
            maps: MapIndex::with(&[(1001, "synthetic", "ab"), (1002, "synthetic", "")]),
            npcs: Npcs::default(),
            monsters: Monsters::default(),
            dialogs: Dialogs::default(),
            shops: Shops::default(),
            spells: Spells::default(),
            levels: Levels::default(),
            boost_costs: crate::boost::BoostCosts::default(),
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
            dungeons: crate::dungeons::Dungeons::default(),
            pets: crate::pets::Pets::default(),
            paddocks: crate::paddocks::Paddocks::default(),
            zaaps: Zaaps::default(),
            known_zaaps: KnownZaaps::default(),
            banks: Default::default(),
            quest_books: Default::default(),
            clock_ms: 0,
            now: 0,
            challenges: false,
            by_initiative: true,
        }
    }

    pub(super) fn handle(&mut self, s: &mut Session, line: &str) -> Reply {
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
            boost_costs: &self.boost_costs,
            start: self.start,
            birth_by_breed: false,
            places: &self.places,
            presence: &mut self.presence,
            items: &self.items,
            inventories: &mut self.inventories,
            fights: &mut self.fights,
            gathering: &mut self.gathering,
            gather: &self.gather,
            recipes: &self.recipes,
            dungeons: &self.dungeons,
            pets: &self.pets,
            paddocks: &self.paddocks,
            zaaps: &self.zaaps,
            known_zaaps: &self.known_zaaps,
            banks: &self.banks,
            quest_books: &self.quest_books,
            clock_ms: self.clock_ms,
            drop_rate: 1,
            fight_challenges: self.challenges,
            fight_by_initiative: self.by_initiative,
        };
        s.handle(line, &mut world, &mut self.store)
    }

    /// The clock of the connection of `s` at the current instant of the realm: the craft that waits and is due is made.
    pub(super) fn craft_tick(&mut self, s: &mut Session) -> Reply {
        let mut world = world_of(self);
        s.craft_tick(&mut world)
    }

    /// `EK` and then half a second: the packets of the craft.
    pub(super) fn craft_after_wait(&mut self, s: &mut Session) -> Reply {
        assert!(self.handle(s, "EK").messages.is_empty(), "the craft waits");
        self.clock_ms += 500;
        self.craft_tick(s)
    }

    /// A ticket for `account` on `server`.
    pub(super) fn ticket(&mut self, account: &str, server: ServerId) -> String {
        let grant = Grant { account: account.into(), server };
        self.store.issue(grant, &mut self.rng).0
    }

    pub(super) fn place_of(&self, id: i64) -> Option<(u32, i32)> {
        self.places.lock().unwrap().get(&CharacterId(id)).copied()
    }
}

/// A session of `account` with Bow (character 1) in the game, after `GC1` and `GI`.
pub(super) fn enter(realm: &mut Realm) -> Session {
    let mut s = Session::new(SERVER);
    let ticket = realm.ticket("conta", SERVER);
    realm.handle(&mut s, &format!("AT{ticket}"));
    realm.handle(&mut s, "AS1");
    realm.handle(&mut s, "GC1");
    realm.handle(&mut s, "GI");
    s
}

/// A realm whose only character (Bow, no place) starts on the first synthetic map, with that map's grid.
pub(super) fn walking() -> (Realm, Grid, i32) {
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
pub(super) fn neighbours(grid: &Grid, from: i32) -> Vec<(u8, i32, bool)> {
    (0..8u8)
        .filter_map(|d| {
            let n = grid.neighbor(from, d, false);
            grid.cell(n)?;
            Some((d, n, grid.walkable(n, false)))
        })
        .collect()
}

/// The walk of the client to `to`: shortest path, compressed (what the client sends in `GA001`).
pub(super) fn walk_to(grid: &Grid, from: i32, to: i32) -> MovePath {
    let cells = find_path(grid, from, to, &PathOptions::default()).unwrap();
    compress(grid, from, &cells, false).unwrap()
}

/// A second group on the synthetic map (the same invented monsters), next to the first one: (map, its cell).
pub(super) fn second_group(realm: &Realm) -> (u32, i32) {
    let map = realm.start.0;
    let cell = realm.monsters.group(map, 1, 0, &realm.maps, &Npcs::default()).expect("a second group").cell;
    (map, cell)
}

/// The synthetic map with a monster group on it (invented monsters 9001 and 9002); the character stands at `from`.
pub(super) fn group_realm() -> (Realm, Grid, i32, i32) {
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
pub(super) fn log_in(realm: &mut Realm, conn: u64) -> Session {
    log_in_entry(realm, conn).0
}

/// Like `log_in`, with the packets of the character choice (`AS1`: the entry of spec 41 §15b).
pub(super) fn log_in_entry(realm: &mut Realm, conn: u64) -> (Session, Vec<ServerMessage>) {
    let mut s = Session::linked(SERVER, conn);
    let ticket = realm.ticket("conta", SERVER);
    realm.handle(&mut s, &format!("AT{ticket}"));
    let entry = realm.handle(&mut s, "AS1").messages;
    realm.handle(&mut s, "GC1");
    (s, entry)
}

/// The group realm with three characters of the account: Bow (1), Belle (2) and Chris (3), all at the start.
pub(super) fn three_heroes() -> (Realm, Grid, i32, i32) {
    let (mut realm, grid, from, group) = group_realm();
    realm.characters =
        Characters::parse("conta:Bow:2:0:5:-1:-1:-1\nconta:Belle:2:0:5:-1:-1:-1\nconta:Chris:2:0:5:-1:-1:-1\n")
            .unwrap();
    (realm, grid, from, group)
}

/// Account and game of a linked connection with the character `id` of the account.
pub(super) fn log_in_as(realm: &mut Realm, conn: u64, id: i64) -> Session {
    let mut s = Session::linked(SERVER, conn);
    let ticket = realm.ticket("conta", SERVER);
    realm.handle(&mut s, &format!("AT{ticket}"));
    realm.handle(&mut s, &format!("AS{id}"));
    realm.handle(&mut s, "GC1");
    s
}

pub(super) fn ending_of(messages: &[ServerMessage]) -> retro_protocol::fight::FightEnd {
    let raw = messages
        .iter()
        .find_map(|m| match m {
            ServerMessage::FightEnded { raw, .. } => Some(raw.clone()),
            _ => None,
        })
        .expect("a GE");
    retro_protocol::fight::read_fight_end(&raw).expect("the end reads back")
}

pub(super) fn info(code: &str, params: &str) -> ServerMessage {
    ServerMessage::Info { code: code.to_owned(), params: Some(params.to_owned()) }
}

/// The world of the realm, as the server builds it for one step.
pub(super) fn world_of(realm: &mut Realm) -> World<'_> {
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
        boost_costs: &realm.boost_costs,
        start: realm.start,
        birth_by_breed: false,
        places: &realm.places,
        presence: &mut realm.presence,
        items: &realm.items,
        inventories: &mut realm.inventories,
        fights: &mut realm.fights,
        gathering: &mut realm.gathering,
        gather: &realm.gather,
        recipes: &realm.recipes,
        dungeons: &realm.dungeons,
        pets: &realm.pets,
        paddocks: &realm.paddocks,
        zaaps: &realm.zaaps,
        known_zaaps: &realm.known_zaaps,
        banks: &realm.banks,
        quest_books: &realm.quest_books,
        clock_ms: realm.clock_ms,
        drop_rate: 1,
        fight_challenges: realm.challenges,
        fight_by_initiative: realm.by_initiative,
    }
}

/// The connection of `s` closes, as the server does when its socket ends (spec 41 §7).
pub(super) fn disconnect(realm: &mut Realm, s: &mut Session) {
    let mut world = world_of(realm);
    s.disconnected(&mut world);
}

/// The clock of the fights at `now`, as the server's clock runs it (spec 41 §7, §11, §13, §15, §16).
pub(super) fn clock(realm: &mut Realm, now: u64) {
    let mut world = world_of(realm);
    away_ticks(now, &mut world);
    connected_ticks(now, &mut world);
}

/// The fighter who plays in fight `id`.
pub(super) fn playing(realm: &Realm, id: FightId) -> i64 {
    let fight = realm.fights.get(id).expect("the fight");
    fight.order[fight.current]
}

/// Two characters (1 and 2) in a fight that started, the first one playing; the second one's connection is `s2`.
pub(super) fn fight_of_two(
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

/// Bow (level 5) fights the group with `energy` and loses it: the character id and the messages of the end.
pub(super) fn lost_group_fight(energy: i64) -> (Realm, CharacterId, Vec<ServerMessage>) {
    let (realm, id, ended, _) = lost_group_fight_from(energy, None);
    (realm, id, ended)
}

/// The lost fight of `lost_group_fight`, with a save point when `save` is given. Also returns the session of the
/// character after the end.
pub(super) fn lost_group_fight_from(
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

pub(super) fn sheet_of(messages: &[ServerMessage]) -> Stats {
    messages
        .iter()
        .find_map(|m| match m {
            ServerMessage::Stats(s) => Some(s.clone()),
            _ => None,
        })
        .expect("a sheet after the fight")
}

pub(super) fn join_places(cells: &[CellId]) -> Vec<i32> {
    cells.iter().map(|c| i32::from(c.0)).collect()
}

// Invented numbers: model 7001 talks (three questions), 7002 has no dialog, 7003 has a question not in the table.
pub(super) const DIALOGS: &str = "N7001:9001\nN7003:9999\nQ9001:5:9101;9102;9103\nQ9002::9104\nQ9003::\n\
    R9101:P9002\nR9102:X\nR9103:F\nR9104:P9003\n";

/// The character Bow in the game on the synthetic map, with three NPCs on it (-1, -2, -3) and the dialogs above.
pub(super) fn talking() -> (Realm, Session) {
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
/// Gives the realm a new in-memory store, to read back what its actions wrote (`persist::testing::reload`).
pub(super) fn with_store(realm: &mut Realm) -> std::sync::Arc<store::Store> {
    let store = std::sync::Arc::new(store::Store::in_memory().unwrap());
    realm.characters = std::mem::take(&mut realm.characters).attach(store.clone());
    store
}

pub(super) fn shop_realm(kamas: u64) -> (Realm, Session) {
    let (mut realm, s) = talking();
    realm.shops = Shops::parse("7001:9101,9102,9103\n").unwrap();
    realm.items = ItemTable::parse("9101:10:1:1:40::\n9102:10:1:1:100::\n").unwrap();
    let id = realm.characters.named("Bow").unwrap().id;
    realm.characters.get_mut(id).unwrap().kamas = kamas;
    (realm, s)
}

pub(super) fn offer(model: u32, price: i64) -> ShopOffer {
    ShopOffer { model, effects: String::new(), currency: None, price, rest: ";".into() }
}

// Invented numbers: model 7004 is the teacher (actor -1). Its answers learn jobs, give and take items, and add kamas.
// 9202 learns the common job 2; 9203 the common 11 and shows 9212; 9204 the common 13 with failure 9213; 9205 the
// common 14; 9206 the magic 43 (base 17); 9207 takes 500 kamas; 9208 gives 2 of 9101; 9209 takes 1 of 9101; 9210
// learns 28; 9211 learns 65.
pub(super) const TEACHING: &str = "N7004:9201\n\
    Q9201::9202;9203;9204;9205;9206;9207;9208;9209;9210;9211\n\
    Q9212::\n\
    Q9213::\n\
    R9202:J2\nR9203:J11,9212\nR9204:J13,9212,9213\nR9205:J14\nR9206:J43\nR9207:K-500\nR9208:G9101,2\n\
    R9209:G9101,-1\nR9210:J28\nR9211:J65\n";

/// Bow (character 1) in front of the teacher, which is actor -1 on the synthetic map, with the dialog above.
pub(super) fn teaching() -> (Realm, Session) {
    let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
    realm.npcs = Npcs::parse("1001:250:2:7004:7104:100:0:-1:-1:-1:,,,,:-1\n").unwrap();
    realm.dialogs = Dialogs::parse(TEACHING).unwrap();
    let s = enter(&mut realm);
    (realm, s)
}

/// Opens the dialog with the teacher and answers `answer` to the first question, as the player does.
pub(super) fn answer_first(realm: &mut Realm, s: &mut Session, answer: u32) -> Vec<ServerMessage> {
    if realm.handle(s, "DC-1").messages.is_empty() {
        panic!("the dialog opens");
    }
    realm.handle(s, &format!("DR9201|{answer}")).messages
}

pub(super) fn job_progress(job: u32, level: u32) -> ServerMessage {
    ServerMessage::JobProgress(vec![retro_protocol::inventory::JobProgress { job, level, experience: (0, 0, 0) }])
}

/// Invented models for the tests: a hat (type 16, level 1) and a sword (type 6, level 3, one hand).
pub(super) const ITEMS: &str = "9001:16:1:2:10:6:1f#0#0#0\n9002:6:3:5:50:1:70#2#0#0#0+1\n";

/// `AA` line with the given name and class (colors: the first one is 255, the others none).
pub(super) fn create_line(name: &str, breed: u16) -> String {
    let colors = [Color(Some(255)), Color::NONE, Color::NONE];
    ClientMessage::CreateCharacter { name: name.into(), breed: BreedId(breed), gender: Gender::Male, colors }.write()
}

/// The names of a list answer, in order.
pub(super) fn names(messages: &[ServerMessage]) -> Vec<String> {
    let [ServerMessage::CharacterList { characters, .. }] = messages else { panic!("{messages:?}") };
    characters.iter().map(|c| c.name.clone()).collect()
}

/// Bow (character 1, with `kamas` kamas) and Breeze (character 2) of one account, each one in the game on the start
/// map, on connections 1 and 2. Returns the messages each connection gets from the others.
pub(super) fn two_traders(
    kamas: u64,
) -> (Realm, Session, Session, std::sync::mpsc::Receiver<ServerMessage>, std::sync::mpsc::Receiver<ServerMessage>) {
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
pub(super) fn trader(realm: &mut Realm, conn: u64, character: i64) -> Session {
    let mut s = Session::linked(SERVER, conn);
    let ticket = realm.ticket("conta", SERVER);
    realm.handle(&mut s, &format!("AT{ticket}"));
    realm.handle(&mut s, &format!("AS{character}"));
    realm.handle(&mut s, "GC1");
    realm.handle(&mut s, "GI");
    s
}

pub(super) fn heard(rx: &std::sync::mpsc::Receiver<ServerMessage>) -> Vec<ServerMessage> {
    rx.try_iter().collect()
}

pub(super) fn invited(realm: &mut Realm, a: &mut Session, b: &mut Session) {
    assert_eq!(realm.handle(a, "ER1|2").messages, vec![ServerMessage::ExchangeAsked { from: 1, to: 2, kind: 1 }]);
    assert_eq!(realm.handle(b, "EA").messages, vec![ServerMessage::ExchangeStarted { kind: 1, target: Some(1) }]);
}

/// Synthetic fishing tables (spec 45 §16): a river fish (skill 124, job 36, from level 0, rods 4001 and 4002, items
/// 1782 and 1844), the river fish of level 10 (skill 125, rod 4001), and the sure_fish (skill 136, always works, rod 2188
/// only), all on object 1 (graphic 7500, 633 ms in use, readies in 1000 ms).
pub(super) fn fishing_tables() -> GatherTable {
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
pub(super) fn fisher(level: u32, weapon: u32) -> (Realm, Session, std::sync::mpsc::Receiver<ServerMessage>) {
    let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
    realm.gather = fishing_tables();
    realm.items = ItemTable::parse("2001:19:1:1:1:1:\n4001:21:1:1:1:1:\n4002:21:1:1:1:1:\n2188:21:1:1:1:1:\n").unwrap();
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
pub(super) fn action_duration(messages: &[ServerMessage]) -> u64 {
    messages
        .iter()
        .find_map(|m| match m {
            ServerMessage::GameAction { fields, .. } => fields.get(1)?.split_once(',')?.1.parse().ok(),
            _ => None,
        })
        .expect("the action of the gathering")
}

/// Synthetic gathering tables (spec 45 §12): a tree (object 1, graphic 7500) that the woodcutter (job 2) takes with
/// skill 6 from level 0 (item 303, 10 XP, respawn 6000 to 10000 ms). The woodcutter needs an axe (tool type 19). The
/// tree is in use for 633 ms and readies in 1000 ms.
pub(super) fn woodcutting_tables() -> GatherTable {
    GatherTable::parse("6:2:1:0:303:10:6000:10000\n", "2:type:19\n", "7500:1:633:1000\n", "1:0\n2:100\n3:300\n4:600\n")
        .unwrap()
}

/// Recipes of the workshops of the test: the one-kind recipe (9001 from 9101) and the two-kind one (9004 from 9101
/// and 9102), both for the lumberjack skill (101) of job 2.
pub(super) fn craft_recipes() -> Recipes {
    Recipes::parse("2:101:9001:9101*1\n2:101:9004:9101*1;9102*1\n").expect("parses")
}

/// The bag of Bow as (model, quantity), in the order of the bag.
pub(super) fn bag_of_bow(realm: &Realm) -> Vec<(u32, u32)> {
    realm.inventories.of("Bow").iter().map(|i| (i.model, i.quantity)).collect()
}

/// Bow at lumberjack level 10 (three places, a chance of 54 for two kinds) with a workshop cell (200) and the craft
/// recipes, in the game on map 1001, through connection 5.
pub(super) fn craftsman() -> (Realm, Session, std::sync::mpsc::Receiver<ServerMessage>) {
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

/// Bow (character 1) at woodcutting level 1 with an axe in hand, in the game on map 1001 with the tree on cell 200,
/// through connection 5. Returns the realm, the session and what connection 5 hears.
pub(super) fn woodcutter() -> (Realm, Session, std::sync::mpsc::Receiver<ServerMessage>) {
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
pub(super) fn tick(realm: &mut Realm, ms: u64) {
    realm.clock_ms = ms;
    let (characters, items) = (&realm.characters, &realm.items);
    let sheet = |id: i64, stats: bool, inv: &Inventories| gather_sheet(characters, items, id, stats, inv);
    crate::gather::tick(ms, &realm.gather, &mut realm.gathering, &mut realm.inventories, &realm.presence, &sheet);
    realm.gathering.doors.tick(&realm.presence, &realm.maps, ms);
}

/// The frames of the object packets, in order.
pub(super) fn frames(messages: &[ServerMessage]) -> Vec<u32> {
    messages
        .iter()
        .filter_map(|m| match m {
            ServerMessage::MapObjects(v) => v.first().map(|o| o.state),
            _ => None,
        })
        .collect()
}

pub(super) fn tree_frame(state: u32) -> ServerMessage {
    ServerMessage::MapObjects(vec![retro_protocol::map::InteractiveState {
        cell: CellId(200),
        state,
        interactive: None,
    }])
}

/// The packets of the actor, without the frames of the object (they go to the map).
pub(super) fn without_frames(messages: Vec<ServerMessage>) -> Vec<ServerMessage> {
    messages.into_iter().filter(|m| !matches!(m, ServerMessage::MapObjects(_))).collect()
}
