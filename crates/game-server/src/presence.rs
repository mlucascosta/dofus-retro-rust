//! Who is in the game and on which map: one entry per open connection of the server, shared by all of them (as the
//! characters are). A connection sends to the others through its outbox, which its own thread writes to its socket;
//! nothing here touches a socket, so it is tested with plain channels.

use crate::parties::{departure_messages, Parties};
use crate::trades::Trades;
use retro_protocol::ids::{CellId, CharacterId};
use retro_protocol::map::{Actor, ActorChange};
use retro_protocol::ServerMessage;
use std::collections::{BTreeMap, HashMap, HashSet};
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
    /// The walking NPCs that follow a character for an escort quest (spec 31 §24).
    pub escorts: crate::escort::Escorts,
    /// Groups (map, group id) in a fight: hidden from their map while it lasts.
    fighting: HashSet<(u32, i64)>,
    /// Groups that left their map after a won fight, with the second they come back (see `respawn_due`).
    gone: BTreeMap<(u32, i64), u64>,
    /// How many times each group came back (its generation: the composition is drawn from it).
    generation: BTreeMap<(u32, i64), u32>,
    /// The cell a random group came back on, drawn when it came back (spec 41 §25); a group without an entry stands on the
    /// cell its generation gives.
    group_cells: BTreeMap<(u32, i64), i32>,
    /// Trades between two players of the map: an invitation or an open trade ends when one of them leaves (see `leave`).
    pub trades: Trades,
    /// Groups of players and their invitations (spec 41 §4w). A map change keeps them; a closed connection leaves them.
    pub parties: Parties,
    /// The guilds and who invited whom to one (spec 53).
    pub guilds: crate::guilds::Guilds,
    /// The collectors of the guilds on the maps (spec 53 §3).
    pub collectors: crate::collectors::Collectors,
    /// The houses and what changed in them (spec 54).
    pub houses: crate::houses::Houses,
    /// The chests inside the houses and who has each one open (spec 54 §2).
    pub chests: crate::chests::Chests,
    /// The markets and what is for sale in them (spec 41 §32).
    pub markets: crate::markets::Markets,
    /// The twelve catalog files (spec 46 §30), read from the folder of the tables; the tables are applied where they act
    /// (the fights, the monster table, the objects, the maps).
    pub catalog: crate::catalogs::Catalog,
    /// The figure each morphed character shows instead of its own (spec 46 §30, the morphs table); kept in memory.
    morphs: BTreeMap<i64, u32>,
    /// The bandit group: when and where it pops (see [`crate::bandits`]).
    pub bandits: crate::bandits::Bandits,
    /// The boss of a dungeon that stands on a room it was drawn for (spec 50 §9).
    pub boss: crate::dungeons::RoamingBoss,
    /// The subarea of each map (spec 53 §6.2); empty without the data, and then no limit per subarea applies.
    pub map_subareas: BTreeMap<u32, u32>,
    /// The position of each map on the world grid and its subarea (spec 46 §31); empty without the data.
    pub map_positions: BTreeMap<u32, crate::collectors::MapPosition>,
    /// The stands of the characters and the merchants on the maps (spec 41 §33).
    pub merchants: crate::merchants::Merchants,
    /// The shortcut bars of the characters (spec 41 §33).
    pub shortcuts: crate::shortcuts::Shortcuts,
    /// The cells that do something when a walk ends on them or an object on them is used (spec 41 §35).
    pub cell_actions: crate::cell_actions::CellActions,
    /// The marriages and the answers at the wedding in progress (spec 41 §35).
    pub marriages: crate::marriages::Marriages,
    /// The objects lying on the ground of the maps (spec 41 §37).
    pub ground: crate::ground::GroundItems,
    /// Who holds each subarea of the conquest (spec 41 §28).
    pub conquest: crate::conquest::Conquest,
    /// What the chat remembers: channels, limits, silence and states (spec 41 §4f).
    pub chat: crate::chat::Chat,
    /// What the moderation commands left: bans, markers, blocks, state and restart (spec 51 §7).
    pub moderation: crate::moderation::Moderation,
    /// The open event and who subscribed to it (spec 51 §11).
    pub events: crate::events::Events,
    /// The auction queue and the prices the sellers set (spec 51 §11).
    pub auctions: crate::auctions::Auctions,
    /// The duels asked and not answered yet (spec 41 §29).
    pub duels: crate::pvp::Duels,
    /// The friends of the accounts (spec 23 §4).
    pub friends: crate::friends::Friends,
    /// The enemies of the accounts (spec 23 §4).
    pub enemies: crate::friends::Friends,
    /// The gifts waiting for each account (spec 41 §3c).
    pub gifts: crate::gifts::Gifts,
    /// The objects whose look sits on a host, to be given back (spec 48 §12b).
    pub eaten: crate::mimibiotes::Eaten,
    /// Characters in a fight and the connection each one plays through (see `join_fight`).
    fight_links: HashMap<i64, ConnId>,
    /// What the console left for each connection to do (spec 51); the connection takes it at its next tick.
    orders: HashMap<ConnId, Vec<crate::commands::Order>>,
    /// What the administration commands changed while the server runs (spec 51 §10).
    pub edits: crate::edits::Edits,
    /// The address each connection came from (spec 51 §10); a connection without one is not in the table.
    conn_ips: HashMap<ConnId, String>,
    /// The size (percent) the console gave each character, 100 for the others (`SIZE`, `INV`).
    sizes: BTreeMap<i64, u32>,
    /// The title the console gave each character (`TITRE`).
    titles: BTreeMap<i64, u32>,
}

impl Presence {
    /// A connection opens; the messages the others send to it come through `outbox`. It is on no map yet.
    pub fn open(&mut self, conn: ConnId, outbox: Sender<ServerMessage>) {
        self.links.insert(conn, Link { outbox, on_map: None });
    }

    /// A connection closes: its character leaves its map, and the others there are told (`GM|-`).
    pub fn close(&mut self, conn: ConnId) {
        self.leave(conn);
        self.fight_links.retain(|_, c| *c != conn);
        self.orders.remove(&conn);
        for other in self.parties.drop_invites(conn) {
            self.send_to(other, ServerMessage::PartyInviteClosed);
        }
        if let Some(departure) = self.parties.leave(conn) {
            for (to, message) in departure_messages(&departure) {
                if to != conn {
                    self.send_to(to, message);
                }
            }
        }
        self.links.remove(&conn);
        self.conn_ips.remove(&conn);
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

    /// What the alignment of `character` shows to the others changed: the actor kept for the later entries takes it, and
    /// the map (the character included) is told with a `GM|~`. Nothing for a character that is not on a map.
    pub fn show_alignment(&mut self, character: CharacterId, side: i64, grade: i64, dishonored: bool) {
        let changed = self.links.values_mut().find_map(|link| {
            let on = link.on_map.as_mut().filter(|on| on.character == character)?;
            on.actor.set_alignment(side, grade, dishonored);
            Some((on.map, on.actor.clone()))
        });
        if let Some((map, actor)) = changed {
            self.send_to_map(map, None, ServerMessage::MapActors(vec![ActorChange::Change(actor)]));
        }
    }

    /// The address the connection `conn` came from.
    pub fn set_ip(&mut self, conn: ConnId, ip: &str) {
        self.conn_ips.insert(conn, ip.to_owned());
    }

    pub fn ip_of(&self, conn: ConnId) -> Option<&str> {
        self.conn_ips.get(&conn).map(String::as_str)
    }

    /// The connections that came from `ip`, in order.
    pub fn conns_with_ip(&self, ip: &str) -> Vec<ConnId> {
        let mut out: Vec<ConnId> = self.conn_ips.iter().filter(|(_, i)| i.as_str() == ip).map(|(c, _)| *c).collect();
        out.sort_unstable();
        out
    }

    /// The size (percent) `character` shows; 100 unless the console changed it.
    pub fn size_of(&self, character: i64) -> u32 {
        self.sizes.get(&character).copied().unwrap_or(100)
    }

    /// `character` shows the size `size` (percent; 0 is invisible): the entries to come and the map (the character
    /// included) get it with a `GM|~`.
    pub fn show_size(&mut self, character: CharacterId, size: u32) {
        if size == 100 {
            self.sizes.remove(&character.0);
        } else {
            self.sizes.insert(character.0, size);
        }
        self.change_actor(character, |actor| {
            if let Some(field) = actor.fields.get_mut(6) {
                let figure = field.split('^').next().unwrap_or("").to_owned();
                *field = format!("{figure}^{size}");
            }
        });
    }

    /// `character` shows the title `title` (0: none), as `GM|~`.
    pub fn show_title(&mut self, character: CharacterId, title: u32) {
        if title == 0 {
            self.titles.remove(&character.0);
        } else {
            self.titles.insert(character.0, title);
        }
        self.change_actor(character, |actor| write_title(actor, title));
    }

    /// What `character` wears now (the accessories as in `GM`: weapon, hat, cloak, pet, shield): the actor kept for the
    /// entries takes it, and the map hears `Oa<character>|<accessories>`, the character itself too.
    pub fn wear(&mut self, character: CharacterId, accessories: &str) {
        let found = self.links.values_mut().find_map(|link| {
            let on = link.on_map.as_mut().filter(|on| on.character == character)?;
            if let Some(field) = on.actor.fields.get_mut(12) {
                *field = accessories.to_owned();
            }
            Some(on.map)
        });
        if let Some(map) = found {
            let message = ServerMessage::ActorAccessories { actor: character.0, accessories: accessories.to_owned() };
            self.send_to_map(map, None, message);
        }
    }

    /// The title `character` shows (0: none).
    pub fn title_of(&self, character: i64) -> u32 {
        self.titles.get(&character).copied().unwrap_or(0)
    }

    /// What the console changed in the look of `character` (size and title) goes into `actor` before it enters a map.
    pub fn dress(&self, actor: &mut Actor, character: CharacterId) {
        if let Some(size) = self.sizes.get(&character.0) {
            if let Some(field) = actor.fields.get_mut(6) {
                let figure = field.split('^').next().unwrap_or("").to_owned();
                *field = format!("{figure}^{size}");
            }
        }
        if let Some(title) = self.titles.get(&character.0) {
            write_title(actor, *title);
        }
    }

    /// Changes the actor of `character` (the one kept for the entries and the one the map sees): the map is told with `GM|~`.
    fn change_actor(&mut self, character: CharacterId, change: impl Fn(&mut Actor)) {
        let changed = self.links.values_mut().find_map(|link| {
            let on = link.on_map.as_mut().filter(|on| on.character == character)?;
            change(&mut on.actor);
            Some((on.map, on.actor.clone()))
        });
        if let Some((map, actor)) = changed {
            self.send_to_map(map, None, ServerMessage::MapActors(vec![ActorChange::Change(actor)]));
        }
    }

    /// The figure the morph of `character` shows, when it has one.
    pub fn morph_of(&self, character: i64) -> Option<u32> {
        self.morphs.get(&character).copied()
    }

    /// `character` takes the figure `figure` (a morph) or goes back to its own `own` (none): the figure kept for the
    /// later entries changes, and the map (the character included) is told with a `GM|~`. Nothing is sent for a character
    /// that is not on a map; it shows the figure when it enters one.
    pub fn show_morph(&mut self, character: CharacterId, figure: Option<u32>, own: u32) {
        match figure {
            Some(figure) => self.morphs.insert(character.0, figure),
            None => self.morphs.remove(&character.0),
        };
        let shown = figure.unwrap_or(own);
        let changed = self.links.values_mut().find_map(|link| {
            let on = link.on_map.as_mut().filter(|on| on.character == character)?;
            let mut fields: Vec<String> = on.actor.write().split(';').map(str::to_owned).collect();
            *fields.get_mut(6)? = format!("{shown}^{}", self.sizes.get(&character.0).copied().unwrap_or(100));
            on.actor = Actor::read(&fields.join(";"));
            Some((on.map, on.actor.clone()))
        });
        if let Some((map, actor)) = changed {
            self.send_to_map(map, None, ServerMessage::MapActors(vec![ActorChange::Change(actor)]));
        }
    }

    /// `character` got on a mount (`look` is the look of the mount) or off it (none): the actor kept for the later entries
    /// takes it, and the map (the character included) is told with a `GM|~`. Nothing is sent for a character that is not on
    /// a map.
    pub fn show_mount(&mut self, character: CharacterId, look: Option<&str>) {
        let changed = self.links.values_mut().find_map(|link| {
            let on = link.on_map.as_mut().filter(|on| on.character == character)?;
            on.actor.set_mount(look.unwrap_or(""));
            Some((on.map, on.actor.clone()))
        });
        if let Some((map, actor)) = changed {
            self.send_to_map(map, None, ServerMessage::MapActors(vec![ActorChange::Change(actor)]));
        }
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

    /// Every character in the game: connection, character, name and map, in the order of the connections.
    pub fn playing(&self) -> Vec<(ConnId, CharacterId, String, u32)> {
        let mut out: Vec<_> = self
            .links
            .iter()
            .filter_map(|(id, l)| {
                let on = l.on_map.as_ref()?;
                Some((*id, on.character, on.actor.name().to_owned(), on.map))
            })
            .collect();
        out.sort_by_key(|(conn, ..)| *conn);
        out
    }

    /// Every character of the world to tell something to: the ones in the game and the ones in a fight (connection and
    /// character), the first ones in the order of the connections.
    pub fn everyone(&self) -> Vec<(ConnId, CharacterId)> {
        let mut out: Vec<(ConnId, CharacterId)> = self.playing().into_iter().map(|(conn, id, ..)| (conn, id)).collect();
        let mut fighting: Vec<(ConnId, CharacterId)> =
            self.fight_links.iter().map(|(id, conn)| (*conn, CharacterId(*id))).collect();
        fighting.sort();
        out.extend(fighting);
        out
    }

    /// Leaves `order` for the connection `conn` (spec 51).
    pub fn give_order(&mut self, conn: ConnId, order: crate::commands::Order) {
        self.orders.entry(conn).or_default().push(order);
    }

    /// Takes the orders left for `conn`.
    pub fn take_orders(&mut self, conn: ConnId) -> Vec<crate::commands::Order> {
        self.orders.remove(&conn).unwrap_or_default()
    }

    /// True when orders wait for `conn`.
    pub fn has_orders(&self, conn: ConnId) -> bool {
        self.orders.contains_key(&conn)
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

    /// The connection of the character in the game on any map.
    pub fn conn_of(&self, character: CharacterId) -> Option<ConnId> {
        self.links.iter().find_map(|(id, l)| l.on_map.as_ref().filter(|on| on.character == character).map(|_| *id))
    }

    /// The connection of the character on `map`, if it is in the game there.
    pub fn find_on_map(&self, map: u32, character: CharacterId) -> Option<ConnId> {
        self.links
            .iter()
            .find_map(|(id, l)| l.on_map.as_ref().filter(|on| on.map == map && on.character == character).map(|_| *id))
    }

    /// The cell the character stands on, if it is in the game on `map` (the actor follows its walks).
    pub fn cell_on_map(&self, map: u32, character: CharacterId) -> Option<i32> {
        self.links.values().find_map(|l| {
            let on = l.on_map.as_ref().filter(|on| on.map == map && on.character == character)?;
            on.actor.cell().map(|c| i32::from(c.0))
        })
    }

    /// Sends `message` to the connection of a character that is playing, on whatever map it is or in a fight (spec 45
    /// §13.3: a reward or an experience gain goes to the character after a change of map). Nothing when none plays it.
    pub fn send_to_player(&self, character: CharacterId, message: ServerMessage) {
        let on_map = self
            .links
            .iter()
            .find_map(|(conn, l)| l.on_map.as_ref().filter(|on| on.character == character).map(|_| *conn));
        if let Some(conn) = on_map.or_else(|| self.fight_links.get(&character.0).copied()) {
            self.send_to(conn, message);
        }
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
        for other in self.trades.close(conn) {
            self.send_to(other, ServerMessage::ExchangeEnded(String::new()));
        }
        let Some(on) = self.links.get_mut(&conn).and_then(|l| l.on_map.take()) else {
            return;
        };
        self.send_to_map(on.map, Some(conn), ServerMessage::MapActors(vec![ActorChange::Leave(on.character.0)]));
        // the escort of the character goes with it
        if let Some(npc) = self.escorts.of(on.character).filter(|npc| npc.map == on.map) {
            self.send_to_map(on.map, Some(conn), ServerMessage::MapActors(vec![ActorChange::Leave(npc.actor)]));
        }
        // a duel asked of the character, or by it, is cancelled when it goes away (spec 41 §29)
        if let Some(other) = self.duels.cancel(on.character.0) {
            self.send_to_map(on.map, Some(conn), crate::pvp::duel_cancelled(on.character.0, other));
        }
    }

    /// The character `character` fights through `conn`: the messages of its fight reach it with `send_to_character`.
    pub fn join_fight(&mut self, conn: ConnId, character: i64) {
        self.fight_links.insert(character, conn);
    }

    /// The character leaves its fight (its end): it hears nothing of the fights any more.
    pub fn leave_fight(&mut self, character: i64) {
        self.fight_links.remove(&character);
    }

    /// The escorts standing on `map` whose character is there too, as the actors the map shows.
    pub fn escort_actors(&self, map: u32) -> Vec<Actor> {
        self.escorts
            .on_map(map)
            .into_iter()
            .filter(|(character, _)| self.find_on_map(map, *character).is_some())
            .map(|(_, npc)| npc.actor())
            .collect()
    }

    /// The character `character`, which fights through a connection, leaves the map it stands on: the others there are
    /// told, and it enters the map it goes to when its client asks for the content (spec 41 §22).
    pub fn leave_fighter(&mut self, character: i64) {
        if let Some(conn) = self.fight_conn(character) {
            self.leave(conn);
        }
    }

    /// The connection of the character `character` while it fights through one (spec 41 §23).
    pub fn fight_conn(&self, character: i64) -> Option<ConnId> {
        self.fight_links.get(&character).copied()
    }

    /// Sends `message` to the connection of the character `character` in a fight (nothing when it has none).
    pub fn send_to_character(&self, character: i64, message: ServerMessage) {
        if let Some(conn) = self.fight_links.get(&character) {
            self.send_to(*conn, message);
        }
    }

    /// Group `group` of `map` goes into a fight: the others there are told (`GM|-` of the group, except `conn`, which
    /// answers it itself), and no entry of the map gets it while the fight lasts.
    pub fn take_group(&mut self, conn: Option<ConnId>, map: u32, group: i64) {
        self.fighting.insert((map, group));
        self.send_to_map(map, conn, ServerMessage::MapActors(vec![ActorChange::Leave(group)]));
    }

    /// True when group `group` of `map` is not on the map: in a fight, or gone after a won fight (until it comes back).
    pub fn group_hidden(&self, map: u32, group: i64) -> bool {
        self.fighting.contains(&(map, group)) || self.gone.contains_key(&(map, group))
    }

    /// How many times group `group` of `map` came back (0 for the first composition).
    pub fn group_generation(&self, map: u32, group: i64) -> u32 {
        self.generation.get(&(map, group)).copied().unwrap_or(0)
    }

    /// The fight of group `group` of `map` was won: the group leaves for good until `delay` seconds after `now`.
    pub fn group_won(&mut self, map: u32, group: i64, now: u64, delay: u64) {
        self.fighting.remove(&(map, group));
        self.gone.insert((map, group), now + delay);
    }

    /// The fight of group `group` of `map` was lost: the group is back on its map, as `actor` (the same group as before).
    pub fn group_lost(&mut self, map: u32, group: i64, actor: Actor) {
        self.fighting.remove(&(map, group));
        self.send_to_map(map, None, ServerMessage::MapActors(vec![ActorChange::Enter(actor)]));
    }

    /// Groups whose respawn time (see `group_won`) is at or before `now` come back: they are in their next generation
    /// from now on. Returns them (map, group id); the caller tells the map (see `announce_group`).
    pub fn respawn_due(&mut self, now: u64) -> Vec<(u32, i64)> {
        let due: Vec<(u32, i64)> = self.gone.iter().filter(|(_, at)| **at <= now).map(|(key, _)| *key).collect();
        for key in &due {
            self.gone.remove(key);
            *self.generation.entry(*key).or_insert(0) += 1;
        }
        due
    }

    /// Puts the dormant bandit groups to sleep (they stay off their maps until [`Presence::bandit_pop`] wakes one) and
    /// reads the state of the bandits from the first row of the catalog.
    pub fn arm_bandits(&mut self, monsters: &crate::monsters::Monsters) {
        let last = self.catalog.bandits.last().map_or(0, |b| b.time);
        self.bandits = crate::bandits::Bandits::new(monsters, last);
        for map in monsters.bandit_maps() {
            if let Some(group) = monsters.bandit_group(map) {
                self.gone.insert((map, group), u64::MAX);
            }
        }
    }

    /// The bandit group pops when its time came (`now_ms`, server clock): it wakes on its map in a new generation. Returns
    /// that group (map, group id), which the caller tells the map.
    pub fn bandit_pop(&mut self, now_ms: u64, monsters: &crate::monsters::Monsters) -> Option<(u32, i64)> {
        let map = self.bandits.due(now_ms)?;
        let group = monsters.bandit_group(map)?;
        self.gone.remove(&(map, group));
        *self.generation.entry((map, group)).or_insert(0) += 1;
        self.bandits.popped(map, now_ms);
        Some((map, group))
    }

    /// Puts the dormant boss groups of a dungeon to sleep (they stay off their rooms until [`Presence::boss_pop`] wakes one).
    pub fn arm_boss(&mut self, monsters: &crate::monsters::Monsters) {
        self.boss = crate::dungeons::RoamingBoss::new(monsters.boss_maps());
        for map in monsters.boss_maps() {
            if let Some(group) = monsters.boss_group(map) {
                self.gone.insert((map, group), u64::MAX);
            }
        }
    }

    /// The boss comes on a room when none stands (at the first call after the start, and after each fight it is beaten
    /// in): it wakes on the room its draw gives, in a new generation. Returns that group (map, group id), which the
    /// caller tells the map.
    pub fn boss_pop(&mut self, monsters: &crate::monsters::Monsters) -> Option<(u32, i64)> {
        let map = self.boss.due()?;
        let group = monsters.boss_group(map)?;
        self.gone.remove(&(map, group));
        *self.generation.entry((map, group)).or_insert(0) += 1;
        self.boss.popped(map);
        Some((map, group))
    }

    /// The fight of group `group` of `map` was won: when it was the boss of the dungeon, the next one comes on a draw.
    pub fn boss_beaten(&mut self, map: u32, group: i64, monsters: &crate::monsters::Monsters) {
        if monsters.boss_group(map) == Some(group) {
            self.boss.beaten(map);
        }
    }

    /// The fight of group `group` of `map` was won: when it was the bandit group, it sleeps again until its next pop.
    pub fn bandit_beaten(&mut self, map: u32, group: i64, monsters: &crate::monsters::Monsters) {
        if monsters.bandit_group(map) == Some(group) {
            self.bandits.beaten(map);
        }
    }

    /// The cell group `group` of `map` came back on, when one was drawn.
    pub fn group_cell(&self, map: u32, group: i64) -> Option<i32> {
        self.group_cells.get(&(map, group)).copied()
    }

    /// Records the cell group `group` of `map` came back on.
    pub fn set_group_cell(&mut self, map: u32, group: i64, cell: i32) {
        self.group_cells.insert((map, group), cell);
    }

    /// The groups of `map` that were away (won fights) are back in their next generation; the players there are told.
    pub fn refresh_groups(&mut self, map: u32) {
        let back: Vec<(u32, i64)> = self.gone.keys().filter(|(m, _)| *m == map).copied().collect();
        for key in back {
            self.gone.remove(&key);
            *self.generation.entry(key).or_insert(0) += 1;
        }
        self.fighting.retain(|(m, _)| *m != map);
    }

    /// The group `actor` is on the map again: the players there are told (`GM|+`).
    pub fn announce_group(&self, map: u32, actor: Actor) {
        self.send_to_map(map, None, ServerMessage::MapActors(vec![ActorChange::Enter(actor)]));
    }

    /// The cells the characters standing on `map` are on.
    pub fn player_cells(&self, map: u32) -> Vec<i32> {
        self.players(map).filter_map(|(_, on)| on.actor.cell()).map(|c| i32::from(c.0)).collect()
    }

    /// The connections on `map`, with their character.
    fn players(&self, map: u32) -> impl Iterator<Item = (ConnId, &OnMap)> + '_ {
        self.links.iter().filter_map(move |(id, l)| l.on_map.as_ref().filter(|on| on.map == map).map(|on| (*id, on)))
    }

    /// Sends `message` to every connection with a character on `map`, but `except`.
    pub fn send_to_map(&self, map: u32, except: Option<ConnId>, message: ServerMessage) {
        for (id, _) in self.players(map) {
            if Some(id) != except {
                if let Some(link) = self.links.get(&id) {
                    let _ = link.outbox.send(message.clone());
                }
            }
        }
    }
}

/// Writes the title into the class field of a character actor (`class,title`).
fn write_title(actor: &mut Actor, title: u32) {
    if let Some(field) = actor.fields.get_mut(5) {
        let class = field.split(',').next().unwrap_or("").to_owned();
        *field = if title == 0 { class } else { format!("{class},{title}") };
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

    #[test]
    fn what_a_character_wears_goes_to_the_map_and_to_the_next_entry() {
        let mut p = Presence::default();
        let (rx1, rx2) = (open(&mut p, 1), open(&mut p, 2));
        let a = actor(1, 100, "Bow");
        p.enter(1, 5, CharacterId(1), a.clone());
        p.enter(2, 5, CharacterId(2), actor(2, 101, "Belle"));
        while rx1.try_recv().is_ok() || rx2.try_recv().is_ok() {}
        p.wear(CharacterId(1), "1a,,,,2b");
        let said = ServerMessage::ActorAccessories { actor: 1, accessories: "1a,,,,2b".into() };
        assert_eq!(rx1.try_recv().unwrap(), said, "the wearer hears it too");
        assert_eq!(rx2.try_recv().unwrap(), said);
        // the next to enter sees the new look of the first one
        let (_rx3, seen) = (open(&mut p, 3), p.enter(3, 5, CharacterId(3), actor(3, 102, "Chris")));
        let first = seen.iter().find(|x| x.write().contains(";Bow;")).unwrap();
        assert_eq!(first.accessories(), vec![Some(0x1a), None, None, None, Some(0x2b)]);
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
        assert!(p.enter(1, 1001, CharacterId(1), actor(1, 200, "Bow")).is_empty(), "alone on the map");
        assert_eq!(first.try_iter().count(), 0, "nothing is sent to the one who enters");
        let others = p.enter(2, 1001, CharacterId(2), actor(2, 201, "Breeze"));
        assert_eq!(others, vec![actor(1, 200, "Bow")]);
        assert_eq!(first.try_iter().collect::<Vec<_>>(), vec![enter_message(&actor(2, 201, "Breeze"))]);
        assert_eq!(second.try_iter().count(), 0);
    }

    #[test]
    fn other_maps_hear_nothing_and_a_closing_character_is_told_to_its_map() {
        let mut p = Presence::default();
        let first = open(&mut p, 1);
        let second = open(&mut p, 2);
        let far = open(&mut p, 3);
        p.enter(1, 1001, CharacterId(1), actor(1, 200, "Bow"));
        p.enter(2, 1001, CharacterId(2), actor(2, 201, "Breeze"));
        p.enter(3, 1002, CharacterId(3), actor(3, 50, "Chris"));
        assert_eq!(first.try_iter().collect::<Vec<_>>(), vec![enter_message(&actor(2, 201, "Breeze"))]);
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
        p.enter(1, 1001, CharacterId(1), actor(1, 200, "Bow"));
        p.enter(2, 1001, CharacterId(2), actor(2, 201, "Breeze"));
        p.enter(3, 1002, CharacterId(3), actor(3, 50, "Chris"));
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
        p.enter(1, 1001, CharacterId(1), actor(1, 200, "Bow"));
        p.set_place(1, CellId(250), 3);
        let others = p.enter(2, 1001, CharacterId(2), actor(2, 201, "Breeze"));
        assert_eq!((others[0].cell(), others[0].direction()), (Some(CellId(250)), Some(3)));
    }

    #[test]
    fn a_name_finds_the_one_in_the_game_and_a_private_message_reaches_only_it() {
        let mut p = Presence::default();
        let first = open(&mut p, 1);
        let second = open(&mut p, 2);
        let _far = open(&mut p, 3);
        assert!(p.find_playing("Bow").is_none(), "nobody is in the game yet");
        p.enter(1, 1001, CharacterId(1), actor(1, 200, "Bow"));
        p.enter(3, 1002, CharacterId(3), actor(3, 50, "Chris"));
        let found = p.find_playing("bow").expect("Bow is found whatever the case");
        assert_eq!(found, (1, CharacterId(1), "Bow".to_owned()));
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
        p.enter(1, 1001, CharacterId(1), actor(1, 200, "Bow"));
        p.enter(2, 1001, CharacterId(2), actor(2, 201, "Breeze"));
        p.enter(3, 1002, CharacterId(3), actor(3, 50, "Chris"));
        let _ = first.try_iter().count();
        let others = p.enter(2, 1002, CharacterId(2), actor(2, 201, "Breeze"));
        assert_eq!(others, vec![actor(3, 50, "Chris")]);
        assert_eq!(first.try_iter().collect::<Vec<_>>(), vec![leave_message(2)]);
        assert_eq!(third.try_iter().collect::<Vec<_>>(), vec![enter_message(&actor(2, 201, "Breeze"))]);
        assert_eq!(second.try_iter().count(), 0);
    }

    #[test]
    fn a_lost_fight_puts_the_same_group_back_on_the_map_for_everyone_there() {
        let mut p = Presence::default();
        let rx = open(&mut p, 1);
        let _ = open(&mut p, 2);
        p.enter(1, 7, CharacterId(1), actor(1, 10, "Bow"));
        p.enter(2, 7, CharacterId(2), actor(2, 11, "Belle"));
        p.take_group(Some(2), 7, -1000);
        assert!(p.group_hidden(7, -1000));
        let _: Vec<ServerMessage> = rx.try_iter().collect();
        p.group_lost(7, -1000, actor(-1000, 40, "9001"));
        assert!(!p.group_hidden(7, -1000), "back on the map");
        let heard: Vec<ServerMessage> = rx.try_iter().collect();
        assert!(
            heard.contains(&ServerMessage::MapActors(vec![ActorChange::Enter(actor(-1000, 40, "9001"))])),
            "{heard:?}"
        );
    }

    #[test]
    fn a_closed_connection_leaves_its_group_and_the_others_are_told() {
        use crate::trades::Player;
        let mut p = Presence::default();
        let heard = open(&mut p, 1);
        let _gone = open(&mut p, 2);
        let player = |conn: ConnId, id: i64| Player { conn, character: CharacterId(id) };
        p.parties.invite(player(1, 1), player(2, 2)).unwrap();
        p.parties.accept(2).unwrap();
        p.close(2);
        assert!(
            heard.try_iter().any(|m| matches!(m, ServerMessage::PartyLeft(w) if w.is_empty())),
            "the one left in the group is told it ended"
        );
        assert!(p.parties.group(1).is_none());
    }
}
