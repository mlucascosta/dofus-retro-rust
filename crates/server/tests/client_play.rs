//! The windowless client application (`client::app::App`, the same state models the windowed shell uses) playing against
//! the Rust server with the whole data pack, on 127.0.0.1, in one process. Each test reads the client's state models
//! (fight state, trade window, group, bag, chat, quest log) and checks them against what the server holds, so a model
//! that does not follow the packets shows. Does nothing without `DOFUS_RETRO_DADOS` (the pack folder); the pack is only
//! read. Run one at a time (`--test-threads=1`).

use client::app::{App, SilentPlayer};
use client::script::{tutorial_start, Goal, Outcome, Script};
use game_server::{persist, Shared as GameShared};
use login_server::{Accounts, Config, ServerEntry, Shared as LoginShared};
use retro_game::fight::FightPhase;
use retro_game::resources::Resources;
use retro_game::ui::{Event, Screen};
use retro_protocol::ids::ServerId;
use retro_protocol::CLIENT_VERSION;
use server::{build_game, Tables};
use server_common::new_shared_tickets;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use store::Store;

/// The map the characters of breed 8 are born on, and the cell.
const BIRTH: (u32, i32) = (10294, 309);

struct Running {
    login: String,
    game: Arc<GameShared>,
    dir: PathBuf,
}

fn pack() -> Option<PathBuf> {
    std::env::var_os("DOFUS_RETRO_DADOS").map(PathBuf::from)
}

/// A level 1 character of breed 8 on its birth map.
fn newborn(account: &str, name: &str) -> store::CharacterRow {
    store::CharacterRow {
        number: 1,
        account: account.into(),
        name: name.into(),
        breed: 8,
        gender: 0,
        level: 1,
        colors: [-1; 3],
        place: Some(BIRTH),
        xp: None,
        kamas: 0,
        life: None,
        energy: 10000,
        save_point: None,
        group: 0,
        mount_share: 0,
        quests: Vec::new(),
        spells: Vec::new(),
        traits: [0; 6],
        capital: 0,
        spell_points: 0,
        alignment: Default::default(),
    }
}

/// Builds the game from the pack with these characters in the store; every account's password is `pass`.
fn serve(pack: &Path, tag: &str, characters: Vec<store::CharacterRow>) -> Running {
    let dir = std::env::temp_dir().join(format!("server-client-play-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Arc::new(Store::open(&dir.join("estado.redb")).unwrap());
    let mut characters = characters;
    for (n, c) in characters.iter_mut().enumerate() {
        c.number = n as u64 + 1;
    }
    let accounts: String = characters.iter().map(|c| format!("{}:pass:Nick{}\n", c.account, c.name)).collect();
    store.save_players(&store::Players { characters, ..store::Players::default() }).unwrap();
    let tickets = new_shared_tickets();
    let loaded = persist::load(store).unwrap();
    let tables = Tables { pack: Some(pack.to_path_buf()), start: Some(BIRTH), ..Tables::default() };
    let game = Arc::new(build_game(ServerId(601), loaded, tickets.clone(), &tables).expect("the tables load"));
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_port = game_listener.local_addr().unwrap().port();
    let shared = game.clone();
    std::thread::spawn(move || game_server::serve(game_listener, shared));
    let login_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let login = login_listener.local_addr().unwrap().to_string();
    let config = Config {
        version: CLIENT_VERSION.into(),
        accounts: Accounts::parse(&accounts).unwrap(),
        servers: vec![ServerEntry { id: ServerId(601), host: "127.0.0.1".into(), port: game_port }],
    };
    let login_state = Arc::new(LoginShared::with_tickets(config, tickets));
    std::thread::spawn(move || login_server::serve(login_listener, login_state));
    Running { login, game, dir }
}

/// One application with its own clock and the screens it passes confirmed, as a player's Enter would.
struct Player {
    app: App,
    t: u64,
    entered: Option<Screen>,
    /// The screens the application showed, in order.
    screens: Vec<Screen>,
    script: Option<Script>,
    outcome: Outcome,
}

impl Player {
    fn new(pack: &Path, running: &Running, account: &str) -> Player {
        let resources = Resources::open(pack, "pt").unwrap();
        let mut app = App::new(Some(resources), running.login.clone(), Box::new(SilentPlayer::default()));
        app.ui.account = account.into();
        app.ui.password = "pass".into();
        Player { app, t: 0, entered: None, screens: Vec::new(), script: None, outcome: Outcome::Running }
    }

    fn play(&mut self, goals: Vec<Goal>) {
        self.script = Some(Script::new(goals));
        self.outcome = Outcome::Running;
    }

    fn in_game(&self) -> bool {
        self.app.ui.screen == Screen::Game && self.app.game.map.is_some()
    }

    /// One tick of the application, 16 ms of its clock; the script, if there is one, plays its next try.
    fn pump(&mut self) {
        self.t += 16;
        self.app.step(self.t);
        if self.screens.last() != Some(&self.app.ui.screen) {
            self.screens.push(self.app.ui.screen);
        }
        if self.entered != Some(self.app.ui.screen) && self.app.ui.screen != Screen::Game {
            self.entered = Some(self.app.ui.screen);
            self.app.event(Event::Confirm);
        }
        if self.in_game() && self.outcome == Outcome::Running {
            if let Some(script) = &mut self.script {
                self.outcome = script.tick(&mut self.app, self.t);
            }
        }
    }

    fn log(&self) -> String {
        let log = self.script.as_ref().map(|s| s.log.clone()).unwrap_or_default();
        let raw = std::env::var_os("PLAY_RAW").is_some();
        log.iter().filter(|l| raw || !l.starts_with("       ")).cloned().collect::<Vec<_>>().join("\n")
    }

    fn id(&self) -> i64 {
        self.app.game.me.expect("the character has an id")
    }
}

/// Pumps the players in turn, in real time, until `done` or the limit; the limit failing panics with `what` and the logs.
fn until(players: &mut [&mut Player], limit: Duration, what: &str, mut done: impl FnMut(&mut [&mut Player]) -> bool) {
    let end = Instant::now() + limit;
    loop {
        for p in players.iter_mut() {
            p.pump();
            if let Outcome::Failed(why) = &p.outcome {
                panic!("{what}: a script failed: {why}\n{}", p.log());
            }
        }
        if done(players) {
            return;
        }
        if Instant::now() >= end {
            let logs: Vec<String> = players.iter().map(|p| p.log()).collect();
            panic!("{what}: not reached in {limit:?}\n{}", logs.join("\n--\n"));
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

/// The goals of the tutorial up to the first fight (inclusive).
fn up_to_the_first_fight() -> Vec<Goal> {
    let mut goals = tutorial_start();
    let at = goals.iter().position(|g| matches!(g, Goal::Fight { .. })).expect("the tutorial has a fight");
    goals.truncate(at + 1);
    goals
}

/// What the server holds of the fight of `hero`: the order of the turns, who plays, the team and the (cell, life) of each
/// fighter, the buffs by fighter, the away count of the hero.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ServerFight {
    started: bool,
    order: Vec<i64>,
    current: Option<i64>,
    team: u8,
    fighters: Vec<(i64, u8, i32, i64)>,
    buffs: Vec<(i64, usize)>,
    away: Option<i32>,
}

fn server_fight(game: &GameShared, hero: i64) -> Option<ServerFight> {
    let fights = game.fights.lock().unwrap();
    let fight = fights.get(fights.find_by_hero(hero)?)?;
    let mut fighters: Vec<(i64, u8, i32, i64)> =
        fight.fighters.iter().map(|f| (f.id, f.team, f.cell, f.life)).collect();
    fighters.sort();
    let mut buffs: Vec<(i64, usize)> =
        fight.fighters.iter().filter(|f| !f.buffs.is_empty()).map(|f| (f.id, f.buffs.len())).collect();
    buffs.sort();
    Some(ServerFight {
        started: fight.started,
        order: fight.order.clone(),
        current: fight.order.get(fight.current).copied(),
        team: fight.fighters.iter().find(|f| f.id == hero)?.team,
        fighters,
        buffs,
        away: fight.away.get(&hero).map(|a| a.turns),
    })
}

/// The same facts as the client's fight state holds them.
fn client_fight(p: &Player) -> Option<ServerFight> {
    let f = p.app.game.fight.as_ref()?;
    let mut fighters: Vec<(i64, u8, i32, i64)> =
        f.fighters.values().filter(|x| !x.summoned).map(|x| (x.id, x.team.unwrap_or(9), x.cell, x.life)).collect();
    fighters.sort();
    let mut buffs: Vec<(i64, usize)> = Vec::new();
    for (who, ..) in &f.effects_on {
        match buffs.iter_mut().find(|(id, _)| id == who) {
            Some(b) => b.1 += 1,
            None => buffs.push((*who, 1)),
        }
    }
    buffs.sort();
    Some(ServerFight {
        started: f.phase == FightPhase::Running,
        order: f.order.clone(),
        current: f.current,
        team: f.my_team,
        fighters,
        buffs,
        away: None,
    })
}

#[test]
fn a_client_that_drops_mid_fight_comes_back_to_the_fight_with_its_state_rebuilt_and_the_clock_running() {
    let Some(pack) = pack() else { return };
    let running = serve(&pack, "reconnect", vec![newborn("alfa", "Reco")]);
    let mut first = Player::new(&pack, &running, "alfa");
    first.play(up_to_the_first_fight());
    // the tutorial up to the first fight: the fight is running and it is the character's turn after its first cast
    until(&mut [&mut first], Duration::from_secs(240), "the fight is running on the first client", |p| {
        let f = p[0].app.game.fight.as_ref();
        f.is_some_and(|f| f.phase == FightPhase::Running && f.my_turn() && f.my_turns >= 1 && !f.turn_casts.is_empty())
    });
    let hero = first.id();
    let before = first.app.game.fight.clone().unwrap();
    let on_server = server_fight(&running.game, hero).expect("the server has the fight");
    assert_eq!(client_fight(&first).unwrap(), on_server, "the client followed the packets of the fight");
    assert!(on_server.away.is_none());

    // the line drops: the server keeps the character in the fight, away, and passes its turn
    drop(first);
    let end = Instant::now() + Duration::from_secs(10);
    while server_fight(&running.game, hero).is_some_and(|f| f.away.is_none()) {
        assert!(Instant::now() < end, "the server marked the character away");
        std::thread::sleep(Duration::from_millis(20));
    }
    // the monsters play and the turn comes back to the away character; the turn clock runs while it is away
    let end = Instant::now() + Duration::from_secs(20);
    while server_fight(&running.game, hero).is_some_and(|f| f.current != Some(hero)) {
        assert!(Instant::now() < end, "the turn came back to the away character");
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(2500));
    let away = server_fight(&running.game, hero).expect("the fight goes on without the player");
    assert!(away.away.is_some_and(|n| n < 20), "its count went down: {away:?}");

    // the same character logs in again: the fight is rebuilt from the packets of the reconnection
    let mut second = Player::new(&pack, &running, "alfa");
    second.play(vec![Goal::Fight { monster: 973 }]);
    until(&mut [&mut second], Duration::from_secs(60), "the fight is rebuilt", |p| {
        p[0].app.game.fight.as_ref().is_some_and(|f| f.phase == FightPhase::Running && f.current.is_some())
    });
    let after = second.app.game.fight.clone().unwrap();
    assert_eq!(second.id(), hero);
    assert_eq!(after.my_team, before.my_team, "same team");
    assert_eq!(after.order, before.order, "same timeline");
    let mut left: Vec<i64> = after.fighters.keys().copied().collect();
    let mut right: Vec<i64> = before.fighters.keys().copied().collect();
    left.sort();
    right.sort();
    assert_eq!(left, right, "same fighters");
    let rebuilt = client_fight(&second).unwrap();
    let on_server = server_fight(&running.game, hero).expect("the server still has the fight");
    assert_eq!(rebuilt.order, on_server.order);
    assert_eq!(rebuilt.team, on_server.team);
    assert_eq!(rebuilt.buffs, on_server.buffs, "same lasting effects as the server holds");
    assert_eq!(rebuilt.fighters.iter().map(|f| (f.0, f.1)).collect::<Vec<_>>(), {
        on_server.fighters.iter().map(|f| (f.0, f.1)).collect::<Vec<_>>()
    });
    // the clock: the turn that was running when the client came back has less than its whole time left
    let left_ms = after.turn_ends_ms.expect("the turn has an end").saturating_sub(second.t);
    assert!(
        left_ms > 0 && left_ms < 29_000,
        "the turn clock kept running while the client was away: {left_ms} ms left"
    );

    // the fight is finished by the second client, which plays its turns again
    until(&mut [&mut second], Duration::from_secs(300), "the fight is won after the reconnection", |p| {
        p[0].outcome == Outcome::Finished
    });
    assert!(second.app.unknown.is_empty(), "every message the server sends is known: {:?}", second.app.unknown);
    let _ = std::fs::remove_dir_all(&running.dir);
}

/// A level 1 item of the pack, the one the trade moves.
const ITEM: u32 = 940;
/// The map of the tutorial where the first monster group stands, and two cells to stand on.
const GROUP_MAP: (u32, i32, i32) = (10295, 218, 219);

/// The bag of a character as the server holds it, by model (bag items only).
fn server_bag(game: &GameShared, name: &str) -> std::collections::BTreeMap<u32, u32> {
    let mut bag = std::collections::BTreeMap::new();
    for i in game.inventories.lock().unwrap().of(name) {
        *bag.entry(i.model).or_insert(0) += i.quantity;
    }
    bag
}

/// The bag as the client's inventory model holds it.
fn client_bag(p: &Player) -> std::collections::BTreeMap<u32, u32> {
    let mut bag = std::collections::BTreeMap::new();
    for i in p.app.game.items.values() {
        *bag.entry(i.model).or_insert(0) += i.quantity;
    }
    bag
}

fn server_kamas(game: &GameShared, name: &str) -> u64 {
    game.characters.lock().unwrap().all().find(|c| c.name == name).map_or(0, |c| c.kamas)
}

#[test]
fn two_clients_form_a_group_trade_and_fight_together_and_each_view_agrees() {
    use retro_protocol::ClientMessage as C;
    let Some(pack) = pack() else { return };
    let mut alfa_row = newborn("alfa", "Alfa");
    alfa_row.place = Some((GROUP_MAP.0, GROUP_MAP.1));
    alfa_row.kamas = 500;
    let mut bravo_row = newborn("bravo", "Bravo");
    bravo_row.place = Some((GROUP_MAP.0, GROUP_MAP.2));
    let running = serve(&pack, "two", vec![alfa_row, bravo_row]);
    let item = running.game.inventories.lock().unwrap().create(&running.game.items, "Alfa", ITEM, 3, false, 0);
    assert!(item > 0);

    let mut alfa = Player::new(&pack, &running, "alfa");
    let mut bravo = Player::new(&pack, &running, "bravo");
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(60), "both clients are on the map", |p| {
        p[0].in_game() && p[1].in_game()
    });
    let (a, b) = (alfa.id(), bravo.id());
    assert_ne!(a, b);
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "each sees the other on the map", |p| {
        p[0].app.game.actors.contains_key(&b) && p[1].app.game.actors.contains_key(&a)
    });
    assert_eq!(client_bag(&alfa), server_bag(&running.game, "Alfa"), "the bag the client shows is the server's");

    // the group: invited, the invitation shows on both sides, accepted, the group is the same on both
    alfa.app.send([C::PartyInvite("Bravo".into())]);
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "the invitation reaches both", |p| {
        p[0].app.game.party_invite.is_some() && p[1].app.game.party_invite.is_some()
    });
    assert_eq!(alfa.app.game.party_invite, bravo.app.game.party_invite, "the same invitation on both sides");
    assert_eq!(bravo.app.game.party_invite.as_ref().map(|i| i.0.as_str()), Some("Alfa"));
    bravo.app.send([C::PartyAccept]);
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "the group forms on both", |p| {
        p.iter().all(|x| x.app.game.party.as_ref().is_some_and(|g| g.members.len() == 2))
    });
    for p in [&alfa, &bravo] {
        let g = p.app.game.party.as_ref().unwrap();
        assert_eq!(g.leader, Some(a), "alfa made the invitation and leads");
        assert_eq!(g.members.keys().copied().collect::<Vec<_>>(), {
            let mut ids = vec![a, b];
            ids.sort();
            ids
        });
        assert!(p.app.game.party_invite.is_none(), "the invitation is closed");
    }
    // the group channel reaches the other member and shows in its chat model, from the server's line
    let said = alfa.app.game.speak_in('$', "ola grupo");
    for o in said {
        if let retro_game::state::Output::Send(m) = o {
            alfa.app.send([m]);
        }
    }
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "the group line reaches both chats", |p| {
        p.iter().all(|x| x.app.game.chat.iter().any(|l| l.channel == "$" && l.text == "ola grupo"))
    });
    let line = bravo.app.game.chat.iter().find(|l| l.text == "ola grupo").unwrap();
    assert_eq!(line.name, "Alfa");

    // the trade: asked, shown to the other, accepted, offers mirrored, both ready, the swap in both bags and purses
    alfa.app.send([C::ExchangeRequest { kind: 1, target: b }]);
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "the trade is asked", |p| {
        p[1].app.game.trade.is_some()
    });
    assert!(alfa.app.game.trade.as_ref().is_some_and(|t| t.asked_by_me && !t.open));
    assert!(bravo.app.game.trade.as_ref().is_some_and(|t| !t.asked_by_me && !t.open && t.partner == a));
    bravo.app.accept_trade();
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "the trade opens on both", |p| {
        p.iter().all(|x| x.app.game.trade.as_ref().is_some_and(|t| t.open))
    });
    alfa.app.trade_item(item, 2);
    alfa.app.trade_kamas(100);
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "the offers show on both", |p| {
        p[1].app.game.trade.as_ref().is_some_and(|t| t.their_kamas == 100 && !t.theirs.is_empty())
            && p[0].app.game.trade.as_ref().is_some_and(|t| t.my_kamas == 100 && !t.mine.is_empty())
    });
    let (mine, theirs) = (alfa.app.game.trade.clone().unwrap(), bravo.app.game.trade.clone().unwrap());
    assert_eq!(mine.mine.iter().map(|x| (x.item, x.quantity)).collect::<Vec<_>>(), [(item, 2)]);
    assert_eq!(theirs.theirs.iter().map(|x| (x.quantity, x.model)).collect::<Vec<_>>(), [(2, Some(ITEM))]);
    alfa.app.trade_ready();
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "alfa's mark shows on both", |p| {
        p[0].app.game.trade.as_ref().is_some_and(|t| t.ready_mine)
            && p[1].app.game.trade.as_ref().is_some_and(|t| t.ready_theirs)
    });
    bravo.app.trade_ready();
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "the trade ends on both", |p| {
        p.iter().all(|x| x.app.game.trade.is_none())
    });
    // let the sheets and bag changes that follow the end arrive
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "the bags follow the swap", |p| {
        client_bag(p[1]) == server_bag(&running.game, "Bravo") && client_bag(p[0]) == server_bag(&running.game, "Alfa")
    });
    assert_eq!(client_bag(&alfa).get(&ITEM), Some(&1));
    assert_eq!(client_bag(&bravo).get(&ITEM), Some(&2));
    assert_eq!((server_kamas(&running.game, "Alfa"), server_kamas(&running.game, "Bravo")), (400, 100));
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(10), "the purses follow the swap", |p| {
        p[0].app.game.stats.as_ref().and_then(|s| s.kamas()) == Some(400)
            && p[1].app.game.stats.as_ref().and_then(|s| s.kamas()) == Some(100)
    });

    // the group fight: alfa walks onto the group, bravo joins in the placement, both play it to the end
    alfa.play(vec![Goal::Fight { monster: 973 }]);
    let mut joined = false;
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(120), "both are in the same fight", |p| {
        if !joined && p[0].app.game.fight.as_ref().is_some_and(|f| f.phase == FightPhase::Placement) {
            p[1].app.send([C::JoinFight(a)]);
            joined = true;
        }
        joined && p[1].app.game.fight.is_some()
    });
    bravo.play(vec![Goal::Fight { monster: 973 }]);
    let mut compared = false;
    until(&mut [&mut alfa, &mut bravo], Duration::from_secs(300), "the group fight is played", |p| {
        let (x, y) = (p[0].app.game.fight.as_ref(), p[1].app.game.fight.as_ref());
        if let (Some(x), Some(y)) = (x, y) {
            if !compared
                && x.phase == FightPhase::Running
                && y.phase == FightPhase::Running
                && x.order.contains(&a)
                && x.order.contains(&b)
                && x.order.len() >= 3
            {
                compared = true;
                assert_eq!(x.order, y.order, "the same timeline on both clients");
                let teams = |f: &retro_game::fight::FightState| -> Vec<(i64, Option<u8>)> {
                    f.fighters.values().filter(|f| !f.summoned).map(|f| (f.id, f.team)).collect()
                };
                assert_eq!(teams(x), teams(y), "the same sides on both clients");
                assert_eq!((x.my_team, y.my_team), (0, 0), "the two characters are on the same side");
                assert!(x.fighters.get(&b).is_some_and(|f| f.team == Some(0)));
            }
        }
        p[0].outcome == Outcome::Finished && p[1].outcome == Outcome::Finished
    });
    assert!(compared, "the two views were compared while the fight ran");
    // each client's end of the fight lists both characters, and the experience it shows is the server's
    for (p, name) in [(&alfa, "Alfa"), (&bravo, "Bravo")] {
        let end =
            p.app.game.last_fight.as_ref().and_then(|f| f.end.clone()).unwrap_or_else(|| panic!("{name}: no end"));
        let mut ids: Vec<i64> = end.entries.iter().map(|e| e.id).collect();
        ids.sort();
        assert_eq!(ids, vec![a.min(b), a.max(b)], "{name}: both characters in the list");
        let mine = end.entries.iter().find(|e| e.id == p.id()).unwrap();
        assert!(mine.xp_won > 0, "{name}: won experience: {mine:?}");
        let on_server = running.game.characters.lock().unwrap().all().find(|c| c.name == name).and_then(|c| c.xp);
        assert_eq!(on_server, Some(mine.xp as u64), "{name}: the experience of the end is the character's");
    }
    assert!(
        alfa.app.unknown.is_empty() && bravo.app.unknown.is_empty(),
        "{:?} {:?}",
        alfa.app.unknown,
        bravo.app.unknown
    );
    let _ = std::fs::remove_dir_all(&running.dir);
}

/// Clicks the button of a window of the game bar, as the player does, and waits until the window is open.
fn open_window(p: &mut Player, role: retro_game::ui::Role, kind: retro_game::windows::Kind) {
    p.app.frame();
    let (x, y) = p.app.ui.game_widget_centre(role).expect("the game bar has the button");
    p.app.event(Event::Click { x, y });
    until(&mut [p], Duration::from_secs(10), "the window opens", |p| p[0].app.ui.window_is(kind));
}

#[test]
fn the_tutorial_is_played_from_login_to_the_second_quest_and_the_state_models_follow_the_packets() {
    use retro_game::ui::Role;
    use retro_game::windows::Kind;
    let Some(pack) = pack() else { return };
    let running = serve(&pack, "tutorial", vec![newborn("alfa", "Tutor")]);
    let mut p = Player::new(&pack, &running, "alfa");
    // the path up to the wool: the first quest (the fight, the turn-in) and the second one taken; the wool itself is hunted
    // from groups a level 1 character may lose to, which the script does not retry
    let mut goals = tutorial_start();
    let wool = goals.iter().position(|g| matches!(g, Goal::Collect { .. })).expect("the tutorial collects wool");
    goals.truncate(wool);
    p.play(goals);
    let mut timeline = false;
    let mut wins = 0;
    let mut last_end = None;
    until(&mut [&mut p], Duration::from_secs(1500), "the tutorial is played", |x| {
        let x = &mut x[0];
        if let Some(f) = x.app.game.fight.as_ref() {
            if f.phase == FightPhase::Running && f.current.is_some() && f.order.contains(&f.me) && f.my_turns >= 1 {
                timeline = true;
            }
        }
        if let Some(end) = x.app.game.last_fight.as_ref().and_then(|f| f.end.clone()) {
            if last_end.as_ref() != Some(&end) {
                wins += 1;
                last_end = Some(end);
            }
        }
        x.outcome == Outcome::Finished
    });
    let log = p.log();
    assert!(timeline, "the fight timeline was followed: the order, the turn that plays, my turns counted\n{log}");
    assert!(wins >= 1, "a fight end reached the client's model\n{log}");
    let hero = p.id();
    assert_eq!(
        p.screens.iter().copied().filter(|s| *s != Screen::Game).collect::<Vec<_>>().first(),
        Some(&Screen::Input),
        "the login screen came first: {:?}",
        p.screens
    );
    assert!(p.screens.contains(&Screen::Characters) && p.screens.last() == Some(&Screen::Game), "{:?}", p.screens);

    // the end of the fight: the experience the client was told is the one the server holds, and the level the same
    let end = last_end.unwrap();
    let mine = end.entries.iter().find(|e| e.id == hero).expect("my line");
    assert!(mine.xp_won > 0 && !mine.dead, "{mine:?}");
    let (level, xp) = {
        let c = running.game.characters.lock().unwrap();
        let c = c.all().find(|c| c.name == "Tutor").unwrap();
        (c.level, c.xp)
    };
    let shown = |p: &Player| p.app.game.stats.as_ref().and_then(|s| s.experience()).map(|e| e.1 as u64);
    let end_at = Instant::now() + Duration::from_secs(10);
    while shown(&p) != xp && Instant::now() < end_at {
        p.pump();
        std::thread::sleep(Duration::from_millis(16));
    }
    let sheets = p
        .app
        .traffic
        .iter()
        .filter(|l| l.starts_with("< As"))
        .map(|l| l.chars().take(40).collect::<String>())
        .collect::<Vec<_>>();
    assert_eq!(shown(&p), xp, "the sheet shows the server's experience; sheets: {sheets:?}; level {level}");
    assert_eq!(p.app.game.level, level, "the level the client shows is the server's");

    // the chat: a line said on the map comes back from the server into the chat model
    for o in p.app.game.speak("bom dia") {
        if let retro_game::state::Output::Send(m) = o {
            p.app.send([m]);
        }
    }
    until(&mut [&mut p], Duration::from_secs(10), "the map line comes back", |x| {
        x[0].app.game.chat.iter().any(|l| l.text == "bom dia" && l.name == "Tutor")
    });

    // the bag: the inventory window opens and the bag it shows is the server's (what the first quest paid)
    open_window(&mut p, Role::OpenInventory, Kind::Inventory);
    assert_eq!(client_bag(&p), server_bag(&running.game, "Tutor"), "{log}");

    // the quest log: opening the window asks the server, and the list is the server's
    open_window(&mut p, Role::OpenQuests, Kind::Quests);
    until(&mut [&mut p], Duration::from_secs(10), "the quest list arrives", |x| !x[0].app.game.quests.is_empty());
    let mut client: Vec<(u32, bool)> = p.app.game.quests.iter().map(|q| (q.id, q.finished)).collect();
    client.sort();
    let mut server: Vec<(u32, bool)> = running
        .game
        .quest_books
        .saved(retro_protocol::ids::CharacterId(hero))
        .iter()
        .map(|q| (q.quest, q.finished))
        .collect();
    server.sort();
    assert_eq!(client, server, "the quest log the client shows is the server's");
    assert!(client.iter().any(|(_, done)| *done), "the first quest of the tutorial is finished: {client:?}");
    assert!(client.iter().any(|(_, done)| !*done), "the second quest is taken and not finished: {client:?}");
    assert!(p.app.unknown.is_empty(), "every message the server sends is known: {:?}", p.app.unknown);
    let _ = std::fs::remove_dir_all(&running.dir);
}
