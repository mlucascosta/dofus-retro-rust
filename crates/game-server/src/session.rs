//! State machine of one game connection. It takes one line and answers with typed messages; no sockets, so it is tested
//! with synthetic lines.
//!
//! Order the client follows: ticket (`AT`), regional version (`AV`), character list (`AL`), choice (`AS<id>`), game
//! creation (`GC1`: `GCK` and the map `GDM`), map content (`GI`: the character as an actor, then `GDK`), walks
//! (`GA001<path>`: `GA<action>;1;<actor>;<path>` or `GA;0`, then `GKK<action>` when the client has played it; spec 41
//! §4c). Map changes and other actors are not there yet. Other messages are read and ignored.

use crate::characters::{Character, Characters};
use crate::maps::MapIndex;
use retro_game::grid::Grid;
use retro_game::pathfinding::{check, PathCheck};
use retro_protocol::ids::{CellId, CharacterId, MapDate, MapId, MapKey, ServerId, SpriteId};
use retro_protocol::map::{Actor, ActorChange};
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
    pub characters: &'a Characters,
    pub maps: &'a MapIndex,
    /// Map and cell of a character whose line has no place.
    pub start: (u32, i32),
    pub places: &'a Places,
}

/// Direction the character looks at when it enters (south-east, the client's default).
const ENTRY_DIRECTION: u8 = 1;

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
}

impl Session {
    pub fn new(server: ServerId) -> Self {
        Session {
            server,
            account: None,
            selected: None,
            place: None,
            direction: ENTRY_DIRECTION,
            grid: None,
            pending: None,
            next_action: 1,
        }
    }

    /// First message of the connection.
    pub fn greeting(&self) -> ServerMessage {
        ServerMessage::GameHello
    }

    /// Handles one line. Lines that do not parse or are not expected in this state get no answer.
    pub fn handle(&mut self, line: &str, world: &World, tickets: &mut TicketStore) -> Reply {
        let Ok(message) = ClientMessage::read(line, ClientPhase::Normal) else {
            return Reply::default();
        };
        if let ClientMessage::SendTicket(ticket) = &message {
            return self.ticket(&ticket.0, tickets);
        }
        let Some(account) = self.account.clone() else {
            return Reply::default();
        };
        let characters = world.characters;
        match message {
            ClientMessage::RequestRegionalVersion => {
                Reply { messages: vec![ServerMessage::RegionalVersion("0".into())], close: false }
            }
            ClientMessage::RequestCharacters => Reply {
                messages: vec![ServerMessage::CharacterList {
                    subscription_ms: 0,
                    characters: characters.of_account(&account).map(|c| summary(c, self.server)).collect(),
                }],
                close: false,
            },
            ClientMessage::SelectCharacter(id) => {
                let mine = characters.get(id).filter(|c| c.account == account);
                let messages = match mine {
                    Some(c) => {
                        self.selected = Some(c.id);
                        vec![ServerMessage::SelectedCharacter(selected(c))]
                    }
                    None => vec![ServerMessage::SelectionRefused],
                };
                Reply { messages, close: false }
            }
            ClientMessage::CreateGame(_) => self.create_game(world),
            ClientMessage::RequestMapContent => self.map_content(world),
            ClientMessage::RequestMove(path) => self.walk(&path),
            ClientMessage::ActionFinished(action) => self.finish(action, world),
            // Creating characters is not part of S2 yet: refused as a general failure.
            ClientMessage::CreateCharacter { .. } => {
                Reply { messages: vec![ServerMessage::CreationRefused(CreationRefusal::Failed)], close: false }
            }
            _ => Reply::default(),
        }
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

    /// `GI`: the character stands on its cell (as an actor), then the map content is complete.
    fn map_content(&mut self, world: &World) -> Reply {
        let (Some(id), Some((_, cell))) = (self.selected, self.place) else {
            return Reply::default();
        };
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
            sprite(c),
            c.colors,
            &[],
        );
        let messages = vec![ServerMessage::MapActors(vec![ActorChange::Enter(actor)]), ServerMessage::MapComplete];
        Reply { messages, close: false }
    }

    /// `GA001<path>`: the path is checked against the grid of the map (`check`: straight segments, walkable cells). A
    /// valid path, or the part of it that can be walked, is answered to this connection; its end is kept until `GKK`.
    /// Anything else is refused with `GA;0`. There are no exits and no other actors yet, so nothing stops a walk.
    fn walk(&mut self, path: &MovePath) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ActionRefused], close: false };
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
        // the notice starts on the cell the character leaves, with direction 0 as the reference server writes it
        let notice = MovePath::read(&format!("a{}{walked}", encode_cell(CellId(from as u16)))).unwrap_or_default();
        Reply { messages: vec![ServerMessage::Movement { action, actor: id.0, path: notice }], close: false }
    }

    /// `GKK<action>`: the client has played its walk. Only the walk that is pending moves the character.
    fn finish(&mut self, action: u32, world: &World) -> Reply {
        let Some((pending, end, direction)) = self.pending else {
            return Reply::default();
        };
        if pending != action {
            return Reply::default();
        }
        self.pending = None;
        self.direction = direction;
        if let (Some(id), Some((map, _))) = (self.selected, self.place) {
            self.place = Some((map, end));
            world.places.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (map, end));
            if let Err(error) = world.characters.save_places(world.places) {
                eprintln!("game-server: the character file was not written: {error}");
            }
        }
        Reply::default()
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
        sprite: sprite(c),
        colors: c.colors,
        equipment: String::new(),
        merchant: false,
        server,
        rest: vec!["0".into()],
    }
}

fn selected(c: &Character) -> SelectedCharacter {
    SelectedCharacter {
        id: c.id,
        name: c.name.clone(),
        level: c.level,
        breed: i32::from(c.breed.0),
        gender: c.gender,
        sprite: sprite(c),
        colors: c.colors,
        inventory: String::new(),
    }
}

/// Placeholder look: the breed number. The real look per breed and gender comes with S5.
fn sprite(c: &Character) -> SpriteId {
    SpriteId(u32::from(c.breed.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_game::pathfinding::{compress, find_path, PathOptions};
    use retro_game::synthetic;
    use retro_protocol::ids::{BreedId, Color, Gender};
    use retro_protocol::path::{Direction, Step};
    use server_common::random::Random;
    use server_common::tickets::Grant;

    const SERVER: ServerId = ServerId(601);

    /// What the tests own: the characters, the maps, the places, the tickets, and the start place.
    struct Realm {
        characters: Characters,
        maps: MapIndex,
        places: Places,
        store: TicketStore,
        rng: Random,
        start: (u32, i32),
    }

    impl Realm {
        /// Characters from `text`; maps 1001 and 1002 without grids; the start place is 1001:200.
        fn new(text: &str) -> Self {
            Realm {
                characters: Characters::parse(text).unwrap(),
                maps: MapIndex::with(&[(1001, "sintetico", "ab"), (1002, "sintetico", "")]),
                places: Places::default(),
                store: TicketStore::default(),
                rng: Random::with_seed(5),
                start: (1001, 200),
            }
        }

        fn handle(&mut self, s: &mut Session, line: &str) -> Reply {
            let world =
                World { characters: &self.characters, maps: &self.maps, start: self.start, places: &self.places };
            s.handle(line, &world, &mut self.store)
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

    /// A session of `conta` with Arco (character 1) in the game, after `GC1` and `GI`.
    fn enter(realm: &mut Realm) -> Session {
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        realm.handle(&mut s, "GC1");
        realm.handle(&mut s, "GI");
        s
    }

    /// A realm whose only character (Arco, no place) starts on the first synthetic map, with that map's grid.
    fn walking() -> (Realm, Grid, i32) {
        let synth = synthetic::maps().remove(0);
        let grid = Grid::from_cells(synth.plain.width, synth.plain.height, &synth.plain.cells);
        let map = synth.plain.id;
        let mut realm = Realm::new("conta:Arco:2:0:5:-1:-1:-1\n");
        realm.maps = MapIndex::with(&[(map, "sintetico", "ab")]);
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
        let mut realm = Realm::new("conta:Arco:2:0:5:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        assert_eq!(realm.handle(&mut s, "AL"), Reply::default());
        assert_eq!(realm.handle(&mut s, "AS1"), Reply::default());
    }

    #[test]
    fn game_is_created_with_the_map_then_the_character_is_an_actor() {
        let mut realm = Realm::new("conta:Arco:2:0:5:-1:-1:-1\nconta:Brisa:4:1:1:-1:-1:-1:1002:44\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        assert_eq!(realm.handle(&mut s, "GC1"), Reply::default(), "no character chosen yet");
        realm.handle(&mut s, "AS1");
        let created = realm.handle(&mut s, "GC1").messages;
        assert_eq!(
            created,
            vec![
                ServerMessage::GameCreated { state: 1, name: "Arco".into() },
                ServerMessage::MapData {
                    map: MapId(1001),
                    data: MapDate("sintetico".into()),
                    key: MapKey("ab".into())
                },
            ]
        );
        let entered = realm.handle(&mut s, "GI").messages;
        let [ServerMessage::MapActors(changes), ServerMessage::MapComplete] = &entered[..] else {
            panic!("expected the actor and GDK, got {entered:?}");
        };
        let [ActorChange::Enter(actor)] = &changes[..] else { panic!("one actor, got {changes:?}") };
        assert_eq!((actor.id(), actor.cell()), (Some(1), Some(CellId(200))));
        // messages after entering get no answer and do not close the connection
        assert_eq!(realm.handle(&mut s, "GA001;1;1;x"), Reply::default());
    }

    #[test]
    fn character_place_wins_over_the_start_place_and_a_map_outside_the_pack_gets_no_answer() {
        let mut realm = Realm::new("conta:Arco:2:0:5:-1:-1:-1:1002:44\nconta:Brisa:4:1:1:-1:-1:-1:9999:1\n");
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
            Realm::new("conta:Arco:2:0:5:-1:-1:-1\nconta:Brisa:4:1:1:255:-1:-1\noutra:Estranho:1:0:1:-1:-1:-1\n");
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
        assert_eq!(names, ["Arco", "Brisa"]);
    }

    #[test]
    fn choice_of_own_character_is_accepted_and_of_another_is_refused() {
        let mut realm =
            Realm::new("conta:Arco:2:0:5:-1:-1:-1\nconta:Brisa:4:1:1:255:-1:-1\noutra:Estranho:1:0:1:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let ok = realm.handle(&mut s, "AS2").messages;
        let [ServerMessage::SelectedCharacter(sel)] = &ok[..] else { panic!("expected ASK, got {ok:?}") };
        assert_eq!((sel.id, sel.name.as_str(), sel.breed, sel.level), (CharacterId(2), "Brisa", 4, 1));
        assert_eq!(realm.handle(&mut s, "AS3").messages, vec![ServerMessage::SelectionRefused]);
        assert_eq!(realm.handle(&mut s, "AS99").messages, vec![ServerMessage::SelectionRefused]);
    }

    #[test]
    fn unknown_ticket_is_refused_and_closes() {
        let mut realm = Realm::new("conta:Arco:2:0:5:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let reply = realm.handle(&mut s, &format!("AT{}", "x".repeat(32)));
        assert_eq!(reply, Reply { messages: vec![ServerMessage::TicketRefused], close: true });
        assert_eq!(realm.handle(&mut s, "AL"), Reply::default());
    }

    #[test]
    fn used_ticket_is_refused() {
        let mut realm = Realm::new("conta:Arco:2:0:5:-1:-1:-1\n");
        let ticket = realm.ticket("conta", SERVER);
        let mut first = Session::new(SERVER);
        assert!(!realm.handle(&mut first, &format!("AT{ticket}")).close);
        let mut second = Session::new(SERVER);
        assert!(realm.handle(&mut second, &format!("AT{ticket}")).close);
        assert_eq!(realm.store.pending(), 0);
    }

    #[test]
    fn ticket_of_another_server_is_refused_and_spent() {
        let mut realm = Realm::new("conta:Arco:2:0:5:-1:-1:-1\n");
        let ticket = realm.ticket("conta", ServerId(602));
        let mut s = Session::new(SERVER);
        assert!(realm.handle(&mut s, &format!("AT{ticket}")).close);
        assert_eq!(realm.store.pending(), 0);
    }

    #[test]
    fn second_ticket_on_the_same_connection_is_refused() {
        let mut realm = Realm::new("conta:Arco:2:0:5:-1:-1:-1\n");
        let first = realm.ticket("conta", SERVER);
        let second = realm.ticket("outra", SERVER);
        let mut s = Session::new(SERVER);
        realm.handle(&mut s, &format!("AT{first}"));
        assert!(realm.handle(&mut s, &format!("AT{second}")).close);
    }

    #[test]
    fn creation_is_refused_for_now() {
        let mut realm = Realm::new("conta:Arco:2:0:5:-1:-1:-1\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let create = ClientMessage::CreateCharacter {
            name: "Nome".into(),
            breed: BreedId(1),
            gender: Gender::Male,
            colors: [Color::NONE; 3],
        }
        .write();
        let reply = realm.handle(&mut s, &create);
        assert_eq!(reply.messages, vec![ServerMessage::CreationRefused(CreationRefusal::Failed)]);
    }

    #[test]
    fn walk_end_is_written_to_the_character_file_and_a_new_server_starts_there() {
        let path = std::env::temp_dir().join(format!(
            "game-server-personagens-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::write(&path, "# personagens\nconta:Arco:2:0:5:-1:-1:-1\nconta:Brisa:4:1:1:-1:-1:-1\n").unwrap();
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
            format!("# personagens\nconta:Arco:2:0:5:-1:-1:-1:{map}:{target}\nconta:Brisa:4:1:1:-1:-1:-1\n")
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
        let [ServerMessage::MapActors(changes), _] = &entered[..] else { panic!("{entered:?}") };
        let [ActorChange::Enter(actor)] = &changes[..] else { panic!("{changes:?}") };
        assert_eq!(actor.cell(), Some(CellId(target as u16)));
        let mut again = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut again, &format!("AT{ticket}"));
        realm.handle(&mut again, "AS1");
        realm.handle(&mut again, "GC1");
        let back = realm.handle(&mut again, "GI").messages;
        let [ServerMessage::MapActors(changes), _] = &back[..] else { panic!("{back:?}") };
        let [ActorChange::Enter(actor)] = &changes[..] else { panic!("{changes:?}") };
        assert_eq!(actor.cell(), Some(CellId(target as u16)));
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
}
