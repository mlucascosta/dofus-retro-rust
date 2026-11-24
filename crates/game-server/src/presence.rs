//! Who is in the game and on which map: one entry per open connection of the server, shared by all of them (as the
//! characters are). A connection sends to the others through its outbox, which its own thread writes to its socket;
//! nothing here touches a socket, so it is tested with plain channels.

use crate::monsters::GROUP_ID;
use retro_protocol::ids::{CellId, CharacterId};
use retro_protocol::map::{Actor, ActorChange};
use retro_protocol::ServerMessage;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

/// Number of a connection, unique while the server runs.
pub type ConnId = u64;

/// A character of a connection that stands on a map: its actor, kept up to date with its walks.
struct OnMap {
    map: u32,
    character: CharacterId,
    actor: Actor,
}

struct Link {
    outbox: Sender<ServerMessage>,
    on_map: Option<OnMap>,
}

/// The open connections and the characters on their maps.
#[derive(Default)]
pub struct Presence {
    links: HashMap<ConnId, Link>,
    /// Maps whose monster group is in a fight: the group is not shown there any more.
    taken: HashSet<u32>,
}

impl Presence {
    /// A connection opens; the messages the others send to it come through `outbox`. It is on no map yet.
    pub fn open(&mut self, conn: ConnId, outbox: Sender<ServerMessage>) {
        self.links.insert(conn, Link { outbox, on_map: None });
    }

    /// A connection closes: its character leaves its map, and the others there are told (`GM|-`).
    pub fn close(&mut self, conn: ConnId) {
        self.leave(conn);
        self.links.remove(&conn);
    }

    /// The character of `conn` stands on `map` as `actor`. The others on that map are told (`GM|+`). Returns the actors
    /// that were already there, sorted by id, for the new character. A connection on another map leaves it first.
    pub fn enter(&mut self, conn: ConnId, map: u32, character: CharacterId, actor: Actor) -> Vec<Actor> {
        if !self.links.contains_key(&conn) {
            return Vec::new();
        }
        self.leave(conn);
        let mut others: Vec<Actor> =
            self.players(map).filter(|(id, _)| *id != conn).map(|(_, on)| on.actor.clone()).collect();
        others.sort_by_key(Actor::id);
        self.send_to_map(map, Some(conn), ServerMessage::MapActors(vec![ActorChange::Enter(actor.clone())]));
        if let Some(link) = self.links.get_mut(&conn) {
            link.on_map = Some(OnMap { map, character, actor });
        }
        others
    }

    /// The character of `conn` stands on `cell` facing `direction`: the actor given to the later entries says so.
    pub fn set_place(&mut self, conn: ConnId, cell: CellId, direction: u8) {
        if let Some(on) = self.links.get_mut(&conn).and_then(|l| l.on_map.as_mut()) {
            on.actor.set_place(cell, direction);
        }
    }

    /// Sends `message` to the others on the map of `conn` (a walk is shown to them with the same action number).
    pub fn send_to_others(&self, conn: ConnId, message: ServerMessage) {
        if let Some(map) = self.links.get(&conn).and_then(|l| l.on_map.as_ref()).map(|on| on.map) {
            self.send_to_map(map, Some(conn), message);
        }
    }

    /// True when a character is in the game through an open connection.
    pub fn is_playing(&self, character: CharacterId) -> bool {
        self.links.values().any(|l| l.on_map.as_ref().is_some_and(|on| on.character == character))
    }

    /// The connection and the character of the one in the game with this name (names do not differ in case).
    pub fn find_playing(&self, name: &str) -> Option<(ConnId, CharacterId, String)> {
        self.links.iter().find_map(|(id, l)| {
            let on = l.on_map.as_ref()?;
            on.actor.name().eq_ignore_ascii_case(name).then(|| (*id, on.character, on.actor.name().to_owned()))
        })
    }

    /// Sends `message` to one open connection (a private message reaches the one it is for and no other).
    pub fn send_to(&self, conn: ConnId, message: ServerMessage) {
        if let Some(link) = self.links.get(&conn) {
            let _ = link.outbox.send(message);
        }
    }

    /// The character of `conn` leaves its map, if it is on one: the others there are told (`GM|-<id>`). Used by a map
    /// change before the character enters the new map with `enter`.
    pub fn leave(&mut self, conn: ConnId) {
        let Some(on) = self.links.get_mut(&conn).and_then(|l| l.on_map.take()) else {
            return;
        };
        self.send_to_map(on.map, Some(conn), ServerMessage::MapActors(vec![ActorChange::Leave(on.character.0)]));
    }

    /// The monster group of `map` goes into a fight: the others there are told (`GM|-` of the group, except `conn`, which
    /// answers it itself), and no entry of the map gets the group from now on.
    pub fn take_group(&mut self, conn: Option<ConnId>, map: u32) {
        self.taken.insert(map);
        self.send_to_map(map, conn, ServerMessage::MapActors(vec![ActorChange::Leave(GROUP_ID)]));
    }

    /// True when the monster group of `map` is in a fight (or was).
    pub fn group_taken(&self, map: u32) -> bool {
        self.taken.contains(&map)
    }

    /// The connections on `map`, with their character.
    fn players(&self, map: u32) -> impl Iterator<Item = (ConnId, &OnMap)> + '_ {
        self.links.iter().filter_map(move |(id, l)| l.on_map.as_ref().filter(|on| on.map == map).map(|on| (*id, on)))
    }

    fn send_to_map(&self, map: u32, except: Option<ConnId>, message: ServerMessage) {
        for (id, _) in self.players(map) {
            if Some(id) != except {
                if let Some(link) = self.links.get(&id) {
                    let _ = link.outbox.send(message.clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_protocol::ids::{Color, SpriteId};
    use std::sync::mpsc::{channel, Receiver};

    fn actor(id: i64, cell: u16, name: &str) -> Actor {
        Actor::character(id, name, 2, 0, CellId(cell), 1, SpriteId(2), [Color::NONE; 3], &[])
    }

    fn open(p: &mut Presence, conn: ConnId) -> Receiver<ServerMessage> {
        let (tx, rx) = channel();
        p.open(conn, tx);
        rx
    }

    fn enter_message(a: &Actor) -> ServerMessage {
        ServerMessage::MapActors(vec![ActorChange::Enter(a.clone())])
    }

    fn leave_message(id: i64) -> ServerMessage {
        ServerMessage::MapActors(vec![ActorChange::Leave(id)])
    }

    #[test]
    fn the_new_character_sees_the_others_and_they_see_it() {
        let mut p = Presence::default();
        let first = open(&mut p, 1);
        let second = open(&mut p, 2);
        assert!(p.enter(1, 1001, CharacterId(1), actor(1, 200, "Arco")).is_empty(), "alone on the map");
        assert_eq!(first.try_iter().count(), 0, "nothing is sent to the one who enters");
        let others = p.enter(2, 1001, CharacterId(2), actor(2, 201, "Brisa"));
        assert_eq!(others, vec![actor(1, 200, "Arco")]);
        assert_eq!(first.try_iter().collect::<Vec<_>>(), vec![enter_message(&actor(2, 201, "Brisa"))]);
        assert_eq!(second.try_iter().count(), 0);
    }

    #[test]
    fn other_maps_hear_nothing_and_a_closing_character_is_told_to_its_map() {
        let mut p = Presence::default();
        let first = open(&mut p, 1);
        let second = open(&mut p, 2);
        let far = open(&mut p, 3);
        p.enter(1, 1001, CharacterId(1), actor(1, 200, "Arco"));
        p.enter(2, 1001, CharacterId(2), actor(2, 201, "Brisa"));
        p.enter(3, 1002, CharacterId(3), actor(3, 50, "Caio"));
        assert_eq!(first.try_iter().collect::<Vec<_>>(), vec![enter_message(&actor(2, 201, "Brisa"))]);
        assert_eq!(far.try_iter().count(), 0);
        p.close(2);
        assert_eq!(first.try_iter().collect::<Vec<_>>(), vec![leave_message(2)]);
        assert_eq!(far.try_iter().count(), 0, "the other map is not told");
        assert_eq!(second.try_iter().count(), 0);
        assert!(!p.is_playing(CharacterId(2)));
        assert!(p.is_playing(CharacterId(1)));
    }

    #[test]
    fn a_walk_reaches_the_others_on_the_map_only() {
        let mut p = Presence::default();
        let walker = open(&mut p, 1);
        let other = open(&mut p, 2);
        let far = open(&mut p, 3);
        p.enter(1, 1001, CharacterId(1), actor(1, 200, "Arco"));
        p.enter(2, 1001, CharacterId(2), actor(2, 201, "Brisa"));
        p.enter(3, 1002, CharacterId(3), actor(3, 50, "Caio"));
        let _ = (other.try_iter().count(), walker.try_iter().count());
        let walk = ServerMessage::ActionRefused;
        p.send_to_others(1, walk.clone());
        assert_eq!(other.try_iter().collect::<Vec<_>>(), vec![walk]);
        assert_eq!(far.try_iter().count(), 0);
        assert_eq!(walker.try_iter().count(), 0, "the walker is not sent its own walk here");
    }

    #[test]
    fn a_later_character_sees_the_last_place_of_the_others() {
        let mut p = Presence::default();
        let _first = open(&mut p, 1);
        let _second = open(&mut p, 2);
        p.enter(1, 1001, CharacterId(1), actor(1, 200, "Arco"));
        p.set_place(1, CellId(250), 3);
        let others = p.enter(2, 1001, CharacterId(2), actor(2, 201, "Brisa"));
        assert_eq!((others[0].cell(), others[0].direction()), (Some(CellId(250)), Some(3)));
    }

    #[test]
    fn a_name_finds_the_one_in_the_game_and_a_private_message_reaches_only_it() {
        let mut p = Presence::default();
        let first = open(&mut p, 1);
        let second = open(&mut p, 2);
        let _far = open(&mut p, 3);
        assert!(p.find_playing("Arco").is_none(), "nobody is in the game yet");
        p.enter(1, 1001, CharacterId(1), actor(1, 200, "Arco"));
        p.enter(3, 1002, CharacterId(3), actor(3, 50, "Caio"));
        let found = p.find_playing("arco").expect("Arco is found whatever the case");
        assert_eq!(found, (1, CharacterId(1), "Arco".to_owned()));
        let message = ServerMessage::WhisperRefused("x".into());
        p.send_to(1, message.clone());
        assert_eq!(first.try_iter().collect::<Vec<_>>(), vec![message]);
        assert_eq!(second.try_iter().count(), 0);
    }

    #[test]
    fn changing_map_leaves_the_first_map_and_enters_the_new_one() {
        let mut p = Presence::default();
        let first = open(&mut p, 1);
        let second = open(&mut p, 2);
        let third = open(&mut p, 3);
        p.enter(1, 1001, CharacterId(1), actor(1, 200, "Arco"));
        p.enter(2, 1001, CharacterId(2), actor(2, 201, "Brisa"));
        p.enter(3, 1002, CharacterId(3), actor(3, 50, "Caio"));
        let _ = first.try_iter().count();
        let others = p.enter(2, 1002, CharacterId(2), actor(2, 201, "Brisa"));
        assert_eq!(others, vec![actor(3, 50, "Caio")]);
        assert_eq!(first.try_iter().collect::<Vec<_>>(), vec![leave_message(2)]);
        assert_eq!(third.try_iter().collect::<Vec<_>>(), vec![enter_message(&actor(2, 201, "Brisa"))]);
        assert_eq!(second.try_iter().count(), 0);
    }
}
