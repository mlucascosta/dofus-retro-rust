//! TCP side of the game server: one thread per connection, framing with `retro-protocol`. The caller chooses the
//! listener; the binaries always bind 127.0.0.1. A connection also hears the others on its map: what they send to it
//! waits in its inbox and is written between two reads of its socket.

use crate::characters::Characters;
use crate::dialogs::Dialogs;
use crate::maps::{MapIndex, DEFAULT_START};
use crate::monsters::Monsters;
use crate::npcs::Npcs;
use crate::presence::{ConnId, Presence};
use crate::session::{respawn_groups, Places, Session, World};
use retro_protocol::frame::{server_frame, Flow, FrameReader};
use retro_protocol::ids::ServerId;
use retro_protocol::ServerMessage;
use server_common::{SharedTickets, TicketStore};
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Longest wait for the client's next bytes before the connection is dropped.
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);

/// Longest wait on the socket before the messages of the others are written: a connection that hears nothing from its
/// client still passes them on this often.
const TICK: Duration = Duration::from_millis(50);

static NEXT_CONNECTION: AtomicU64 = AtomicU64::new(1);

/// The server clock: the system time plus an offset that only `advance` moves (tests use it to let time pass). Clones
/// share the offset.
#[derive(Debug, Clone, Default)]
pub struct Clock(Arc<AtomicU64>);

impl Clock {
    /// Milliseconds since the epoch, plus the advance.
    pub fn millis(&self) -> u64 {
        let system = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        system.saturating_add(self.0.load(Ordering::Relaxed))
    }

    /// Seconds since the epoch, plus the advance.
    pub fn secs(&self) -> u64 {
        self.millis() / 1000
    }

    /// Moves the clock forward by `ms` milliseconds, for every clone.
    pub fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::Relaxed);
    }
}

/// What all connections share.
pub struct Shared {
    pub server: ServerId,
    /// The time the server counts (see `Clock`).
    pub clock: Clock,
    /// Drop rate of the server (`system.server.game.rate.drop` of the reference; default 1): it multiplies the chance of
    /// every rolled drop of a won fight.
    pub drop_rate: u32,
    /// The characters. A creation or a deletion changes them, and the file they are read from.
    pub characters: Mutex<Characters>,
    /// Tickets handed out by the login. Shared with the login when both run in the same process.
    pub tickets: SharedTickets,
    /// Date and key of each map (empty without a data pack: then no map is sent).
    pub maps: MapIndex,
    /// NPCs of the maps (read-only once the server runs).
    pub npcs: Npcs,
    /// Monster groups of the maps (read-only once the server runs).
    pub monsters: Monsters,
    /// Dialogs with the NPCs (read-only once the server runs).
    pub dialogs: Dialogs,
    /// Items each NPC model sells (read-only once the server runs; empty without a file).
    pub shops: crate::shops::Shops,
    /// Item models (read-only once the server runs; empty without a file).
    pub items: crate::items::ItemTable,
    /// Objects the characters carry (written to their file when they change).
    pub inventories: Mutex<crate::inventories::Inventories>,
    /// Spell tables and the starting spells of the classes (read-only once the server runs; empty without a folder).
    pub spells: crate::spells::Spells,
    /// Experience each level needs (read-only once the server runs; empty without a folder).
    pub levels: crate::experience::Levels,
    /// The capital cost of the base stats by class (spec 46 §6.21); empty without a file.
    pub boost_costs: crate::boost::BoostCosts,
    /// Map and cell of a character whose line has no place.
    pub start: (u32, i32),
    /// A character without a place is born where its class is born instead of at `start` (the reference without a
    /// configured start).
    pub birth_by_breed: bool,
    /// Where each character stands after its last walk (kept while the process runs).
    pub places: Places,
    /// The open connections and the characters on their maps.
    pub presence: Mutex<Presence>,
    /// The fights in progress, by id (a session keeps the id of its fight).
    pub fights: Mutex<crate::fights::Fights>,
    /// The gathering tables (spec 45 §9; empty without `--gather`).
    pub gather: crate::jobs::GatherTable,
    /// The recipes of the workshops (spec 46 §10); empty without a file.
    pub recipes: crate::crafting::Recipes,
    /// The dungeons (spec 50); empty without a file.
    pub dungeons: crate::dungeons::Dungeons,
    /// The pet models (spec 52); empty without a file.
    pub pets: crate::pets::Pets,
    /// The mount paddocks (spec 52 §3); empty without a file.
    pub paddocks: crate::paddocks::Paddocks,
    /// The zaaps of the maps (spec 46 §11); empty without a file.
    pub zaaps: crate::zaaps::Zaaps,
    /// The zaaps each character has learned (spec 41 §24).
    pub known_zaaps: crate::zaaps::KnownZaaps,
    /// The kamas the banks of the accounts hold (spec 21 §4); the items are in the inventories.
    pub banks: crate::bank::Banks,
    /// Quest catalog and each character's progress (spec 41 §26). The progress is written with the character.
    pub quest_books: crate::quests::QuestBooks,
    /// The objects of the maps, their queue, and the jobs of the characters (spec 45 §12). Locked after the others.
    pub gathering: Mutex<crate::gather::Gathering>,
    /// When the mounts last rested and the pens last worked (spec 52 §7.5).
    pub breeding: Mutex<crate::breeding::Schedule>,
}

impl Shared {
    pub fn new(server: ServerId, characters: Characters, tickets: SharedTickets) -> Self {
        Shared {
            server,
            clock: Clock::default(),
            drop_rate: 1,
            characters: Mutex::new(characters),
            tickets,
            maps: MapIndex::default(),
            npcs: Npcs::default(),
            monsters: Monsters::default(),
            dialogs: Dialogs::default(),
            shops: crate::shops::Shops::default(),
            items: crate::items::ItemTable::default(),
            inventories: Mutex::new(crate::inventories::Inventories::default()),
            spells: crate::spells::Spells::default(),
            levels: crate::experience::Levels::default(),
            boost_costs: crate::boost::BoostCosts::default(),
            start: DEFAULT_START,
            birth_by_breed: false,
            places: Places::default(),
            presence: Mutex::new(Presence::default()),
            fights: Mutex::new(crate::fights::Fights::default()),
            gather: crate::jobs::GatherTable::default(),
            recipes: crate::crafting::Recipes::default(),
            dungeons: crate::dungeons::Dungeons::default(),
            pets: crate::pets::Pets::default(),
            paddocks: crate::paddocks::Paddocks::default(),
            zaaps: crate::zaaps::Zaaps::default(),
            known_zaaps: Default::default(),
            banks: Default::default(),
            quest_books: Default::default(),
            gathering: Mutex::new(crate::gather::Gathering::default()),
            breeding: Mutex::new(crate::breeding::Schedule::default()),
        }
    }
}

/// Brings back the monster groups whose respawn time came, and tells the players of their maps (see `respawn_groups`).
fn respawn_tick(shared: &Shared) {
    let mut presence = shared.presence.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let due = respawn_groups(shared.clock.secs(), &shared.monsters, &shared.maps, &shared.npcs, &mut presence);
    // a bandit pop is written, so a restart does not draw its wait again
    let popped = presence.bandits.active().is_some_and(|map| due.iter().any(|&(m, _)| m == map));
    let last = presence.bandits.last_ms();
    drop(presence);
    if popped {
        let store = shared.characters.lock().unwrap_or_else(|p| p.into_inner()).store().cloned();
        if let Some(Err(error)) = store.map(|s| s.put_bandit_last(last)) {
            eprintln!("game-server: the bandit pop was not written: {error}");
        }
    }
}

/// Brings the objects of the maps whose change is due (a gathering ends, an object is ready again), and tells the
/// players of their maps. Locks in the order of `connection`: characters, presence, bags, then the gathering.
fn gather_tick(shared: &Shared) {
    let characters = shared.characters.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let presence = shared.presence.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut inventories = shared.inventories.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut gathering = shared.gathering.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let sheet = |id: i64, stats: bool, inv: &crate::inventories::Inventories| {
        crate::session::gather_sheet(&characters, &shared.items, id, stats, inv)
    };
    crate::gather::tick(shared.clock.millis(), &shared.gather, &mut gathering, &mut inventories, &presence, &sheet);
    gathering.doors.tick(&presence, &shared.maps, shared.clock.millis());
}

/// The hour of rest of the mounts and the work of the pens of the paddocks (spec 52 §7.5); the maps are told of the
/// breeding objects that wore. Locks in the order of `connection`: presence, then the bags.
fn breeding_tick(shared: &Shared) {
    let characters = shared.characters.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let presence = shared.presence.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut inventories = shared.inventories.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut schedule = shared.breeding.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let now = i64::try_from(shared.clock.millis()).unwrap_or(i64::MAX);
    let mut rng = crate::item_roll::ItemRng::seeded(now as u64);
    let changed = crate::breeding::tick(inventories.mounts_mut(), &mut schedule, now, &mut |lo, hi| rng.range(lo, hi));
    if !changed.is_empty() {
        crate::persist::save_paddocks_of(characters.store(), inventories.mounts());
    }
    let walked = crate::breeding::walk_pens(
        inventories.mounts_mut(),
        &mut schedule,
        now,
        &|map| shared.maps.grid(map),
        &|map| shared.paddocks.get(map).map(|p| (p.mount_cell, p.door)),
        &mut |lo, hi| rng.range(lo, hi),
    );
    for (map, notice) in walked {
        presence.send_to_map(map, None, notice);
    }
    let left = std::mem::take(&mut schedule.left);
    if !left.is_empty() {
        crate::persist::save_paddocks_of(characters.store(), inventories.mounts());
        crate::breeding::tell_departures(&presence, &characters, &left);
    }
    for (map, cell, object) in changed {
        let rest = vec![object.model.to_string(), "1".into(), object.durability.to_string(), object.max.to_string()];
        let notice = retro_protocol::ServerMessage::GroundObject(retro_protocol::map::GroundObject {
            placed: true,
            cell: retro_protocol::ids::CellId(cell as u16),
            rest,
        });
        presence.send_to_map(map, None, notice);
    }
}

/// One tick of the patrol of every walking NPC (spec 31 §24): each NPC with a route takes one step toward the next
/// cell of its route, and the players of its map are told of the movement. Locks in the order of `connection`:
/// presence, then the bags.
fn escort_patrol_tick(shared: &Shared) {
    let presence = shared.presence.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let walked = presence.escorts.patrol_tick(|map| shared.maps.grid(map));
    drop(presence);
    for (map, notices) in walked {
        for notice in notices {
            shared.presence.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).send_to_map(map, None, notice);
        }
    }
}

/// Closes the server when the console asked for it (`EXIT`, or a `SHUTDOWN` whose countdown ran out): the state of the
/// players is written first.
fn restart_tick(shared: &Shared) {
    let due = shared.presence.lock().unwrap_or_else(|p| p.into_inner()).moderation.restart_due(shared.clock.secs());
    if due == crate::moderation::Restart::Now {
        if let Err(message) = crate::persist::save_shared(shared) {
            eprintln!("game-server: {message}");
        }
        std::process::exit(0);
    }
}

/// Runs the clock of the fights: the counts of the fighters whose player is away (spec 41 §7), their removal when the count
/// is at zero (§11), the turns of the connected fighters and the placement times (§18, §19), the passes when a turn is up,
/// and the end of the fights they finish (§13). Locks in the order of `connection` (see `with_world`).
fn fight_tick(shared: &Shared) {
    with_world(shared, |world, _| {
        let now = shared.clock.millis();
        crate::session::away_ticks(now, world);
        crate::session::connected_ticks(now, world);
    });
}

/// Accepts connections forever, one thread each.
pub fn serve(listener: TcpListener, shared: Arc<Shared>) {
    crate::commands::mark_start();
    let clock = shared.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        respawn_tick(&clock);
        gather_tick(&clock);
        fight_tick(&clock);
        breeding_tick(&clock);
        escort_patrol_tick(&clock);
        restart_tick(&clock);
    });
    for stream in listener.incoming().flatten() {
        let shared = shared.clone();
        std::thread::spawn(move || connection(stream, &shared));
    }
}

/// One connection from its opening to its end: it is open in the presence while its lines are read.
fn connection(stream: TcpStream, shared: &Shared) {
    let conn: ConnId = NEXT_CONNECTION.fetch_add(1, Ordering::Relaxed);
    let (outbox, inbox) = channel();
    let ip = stream.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    {
        let mut presence = shared.presence.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if presence.moderation.is_ip_banned(&ip) {
            return;
        }
        presence.open(conn, outbox);
        presence.set_ip(conn, &ip);
    }
    let mut session = Session::linked(shared.server, conn);
    lines(stream, shared, &mut session, &inbox);
    with_world(shared, |world, tickets| {
        session.disconnected(world);
        if let Some(account) = session.account_name() {
            tickets.leave(account);
        }
    });
    shared.presence.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).close(conn);
}

/// Runs `f` with the state of the server, locked in the order of `connection`: tickets, characters, presence, bags, fights
/// and gathering.
fn with_world<T>(shared: &Shared, f: impl FnOnce(&mut World, &mut TicketStore) -> T) -> T {
    let mut tickets = shared.tickets.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut characters = shared.characters.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut presence = shared.presence.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut inventories = shared.inventories.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut fights = shared.fights.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut gathering = shared.gathering.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut world = World {
        characters: &mut characters,
        maps: &shared.maps,
        npcs: &shared.npcs,
        monsters: &shared.monsters,
        now: shared.clock.secs(),
        dialogs: &shared.dialogs,
        shops: &shared.shops,
        spells: &shared.spells,
        levels: &shared.levels,
        boost_costs: &shared.boost_costs,
        start: shared.start,
        birth_by_breed: shared.birth_by_breed,
        places: &shared.places,
        presence: &mut presence,
        items: &shared.items,
        inventories: &mut inventories,
        fights: &mut fights,
        gathering: &mut gathering,
        gather: &shared.gather,
        recipes: &shared.recipes,
        dungeons: &shared.dungeons,
        pets: &shared.pets,
        paddocks: &shared.paddocks,
        zaaps: &shared.zaaps,
        known_zaaps: &shared.known_zaaps,
        banks: &shared.banks,
        quest_books: &shared.quest_books,
        clock_ms: shared.clock.millis(),
        drop_rate: shared.drop_rate,
        fight_challenges: true,
        fight_by_initiative: true,
    };
    f(&mut world, &mut tickets)
}

fn lines(mut stream: TcpStream, shared: &Shared, session: &mut Session, inbox: &Receiver<ServerMessage>) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(TICK));
    if send(&mut stream, &session.greeting()).is_err() {
        return;
    }
    let mut reader = FrameReader::new(Flow::FromClient);
    let mut buf = [0u8; 4096];
    let mut idle = Duration::ZERO;
    loop {
        match stream.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => {
                idle = Duration::ZERO;
                if reader.feed(&buf[..n]).is_err() {
                    return;
                }
                while let Some(line) = reader.next_message() {
                    let reply = with_world(shared, |world, tickets| session.handle(&line, world, tickets));
                    for message in &reply.messages {
                        if send(&mut stream, message).is_err() {
                            return;
                        }
                    }
                    if reply.close {
                        let _ = stream.shutdown(Shutdown::Both);
                        return;
                    }
                }
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                idle += TICK;
                if idle >= IDLE_TIMEOUT {
                    return;
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return,
        }
        // the login asked to close this connection: the same account tried to enter again
        if let Some(account) = session.account_name() {
            if shared.tickets.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take_kick(account) {
                let _ = stream.shutdown(Shutdown::Both);
                return;
            }
        }
        if session.craft_waiting() {
            let reply = with_world(shared, |world, _| session.craft_tick(world));
            for message in &reply.messages {
                if send(&mut stream, message).is_err() {
                    return;
                }
            }
        }
        if session.orders_waiting(&shared.presence.lock().unwrap_or_else(|poisoned| poisoned.into_inner())) {
            let reply = with_world(shared, |world, _| session.orders_tick(world));
            for message in &reply.messages {
                if send(&mut stream, message).is_err() {
                    return;
                }
            }
            if reply.close {
                let _ = stream.shutdown(Shutdown::Both);
                return;
            }
        }
        for message in inbox.try_iter() {
            if send(&mut stream, &message).is_err() {
                return;
            }
        }
    }
}

fn send(stream: &mut TcpStream, message: &ServerMessage) -> std::io::Result<()> {
    stream.write_all(&server_frame(&message.write()))
}

#[cfg(test)]
mod tests {
    use super::Clock;

    #[test]
    fn clock_advance_moves_every_clone_and_both_units() {
        let clock = Clock::default();
        let other = clock.clone();
        let (ms, secs) = (clock.millis(), clock.secs());
        other.advance(30_000);
        assert!(clock.millis() >= ms + 30_000, "the clone advanced the shared clock");
        assert!(clock.secs() >= secs + 30);
        assert!(clock.millis() < ms + 30_000 + 5_000, "only the advance and the real time passed");
    }
}
