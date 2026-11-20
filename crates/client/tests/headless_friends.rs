//! Friends and enemies without a window (`23-amigos.md`), against the fake server and the synthetic pack: the
//! friends window asks for both lists, the menu of another player adds them, and the panel takes one off.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig, NEIGHBOR_ID, NEIGHBOR_NICKNAME};
use retro_game::character::{self, FriendRow};
use retro_game::compositor::{CpuCompositor, Painter};
use retro_game::dialog::action;
use retro_game::resources::Resources;
use retro_game::synthetic;
use retro_game::ui::{Event, Role, Screen};
use retro_game::windows::{Kind, ACTION_COLUMN, RESERVE_BOX, ROW};
use std::time::{Duration, Instant};

fn until(app: &mut App, clock: &mut u64, what: &str, cond: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !cond(app) {
        assert!(Instant::now() < end, "waiting for {what}; screen {:?}, notice {:?}", app.ui.screen, app.ui.notice);
        *clock += 16;
        app.step(*clock);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn draw(app: &mut App) {
    let rec = app.resources.as_mut().expect("the pack");
    let scene = app.ui.scene(&app.game, Some(&mut *rec));
    CpuCompositor::default().draw(&scene, rec);
}

fn sent(srv: &FakeServer, prefix: &str) -> Vec<String> {
    let p = format!("jogo:{prefix}");
    srv.received().into_iter().filter(|l| l.starts_with(&p)).collect()
}

fn rows(app: &App) -> Vec<String> {
    app.ui.window.as_ref().unwrap().rows(&app.game, app.resources.as_ref())
}

/// Clicks the menu entry of another player.
fn menu(app: &mut App, entry: u32) {
    let cell = app.game.actors[&NEIGHBOR_ID].cell;
    let (x, y) = app.game.map.as_ref().unwrap().grid.center(cell);
    app.event(Event::Click { x, y: y + 2.0 });
    draw(app);
    let w = app.ui.menu_boxes.borrow().iter().find(|(a, _)| *a == entry).expect("the entry").1;
    app.event(Event::Click { x: w.x + 10.0, y: w.y + 4.0 });
}

#[test]
fn lists_add_from_the_menu_and_remove() {
    let pack = std::env::temp_dir().join(format!("cliente-amigos-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let mut t = 0u64;
    app.event(Event::Confirm);
    until(&mut app, &mut t, "servers", |a| a.ui.screen == Screen::Servers);
    app.event(Event::Confirm);
    until(&mut app, &mut t, "characters", |a| a.ui.screen == Screen::Characters);
    app.event(Event::Confirm);
    until(&mut app, &mut t, "the neighbor on the map", |a| a.game.actors.contains_key(&NEIGHBOR_ID));

    // the menu of the neighbor adds it to the friends; a second time is refused with a notice
    menu(&mut app, action::PLAYER_FRIEND);
    until(&mut app, &mut t, "the neighbor among the friends", |a| {
        a.game.friends.iter().any(|f| f.nickname == NEIGHBOR_NICKNAME)
    });
    assert_eq!(sent(&srv, "FA"), ["jogo:FA%Vizinho"]);
    menu(&mut app, action::PLAYER_FRIEND);
    until(&mut app, &mut t, "the refusal", |a| a.game.infos.iter().any(|i| i.contains("já está na lista")));
    // the fake server has no enemies: asking to add one is refused as not found
    menu(&mut app, action::PLAYER_ENEMY);
    until(&mut app, &mut t, "the second refusal", |a| a.game.infos.iter().any(|i| i.contains("não foi encontrado")));
    assert_eq!(sent(&srv, "iA"), ["jogo:iA%Vizinho"]);

    // the friends window asks for both lists: the old friend (not connected) and the neighbor (connected, level 5)
    let button = app.ui.layout(Screen::Game).widget(Role::OpenFriends).expect("the friends button of the bar");
    app.event(Event::Click { x: button.x + button.w / 2.0, y: button.y + button.h / 2.0 });
    assert_eq!(app.ui.window.as_ref().map(|w| w.kind), Some(Kind::Friends));
    until(&mut app, &mut t, "the lists", |a| a.game.friends.len() == 2 && !sent(&srv, "iL").is_empty());
    assert_eq!(sent(&srv, "FL"), ["jogo:FL"]);
    assert_eq!(
        rows(&app),
        ["Amigos", "  amigo-velho (desconectado)", "  vizinho-conta (Vizinho, nível 5)", "Inimigos", "  (ninguém)"]
    );

    // "remove" on the old friend takes it off the list
    let row = character::friend_rows(&app.game)
        .iter()
        .position(|r| *r == FriendRow::Entry { enemy: false, index: 0 })
        .unwrap();
    let (x0, y0, w, _) = RESERVE_BOX;
    app.event(Event::Click { x: x0 + w - 2.0 * ACTION_COLUMN + 10.0, y: y0 + 24.0 + row as f32 * ROW + 3.0 });
    until(&mut app, &mut t, "the old friend removed", |a| a.game.friends.len() == 1);
    assert_eq!(sent(&srv, "FD"), ["jogo:FD*amigo-velho"]);
    assert_eq!(app.game.friends[0].nickname, NEIGHBOR_NICKNAME);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn invite_to_a_group_kick_and_leave() {
    use retro_game::character::PartyRow;
    let pack = std::env::temp_dir().join(format!("cliente-grupo-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let mut t = 0u64;
    app.event(Event::Confirm);
    until(&mut app, &mut t, "servers", |a| a.ui.screen == Screen::Servers);
    app.event(Event::Confirm);
    until(&mut app, &mut t, "characters", |a| a.ui.screen == Screen::Characters);
    app.event(Event::Confirm);
    until(&mut app, &mut t, "the neighbor on the map", |a| a.game.actors.contains_key(&NEIGHBOR_ID));
    let me = app.game.me.unwrap();

    // the menu of the neighbor invites; it accepts at once: a group of two, led by the character
    menu(&mut app, action::PLAYER_PARTY);
    until(&mut app, &mut t, "the group", |a| a.game.party.as_ref().is_some_and(|p| p.members.len() == 2));
    assert_eq!(sent(&srv, "PI"), ["jogo:PIVizinho"]);
    assert_eq!(app.game.party.as_ref().unwrap().leader, Some(me));
    assert!(app.game.party_invite.is_none(), "the invitation closed when the group was made");
    assert_eq!(app.ui.window.as_ref().map(|w| w.kind), Some(Kind::Party));
    let r = rows(&app);
    assert!(r.contains(&"Quadrado, nível 1, vida 55/55 [líder]".to_owned()), "{r:?}");
    assert!(r.contains(&"Vizinho, nível 5, vida 40/55".to_owned()), "{r:?}");
    assert_eq!(r.last().unwrap(), "Sair do grupo");

    // the leader takes the neighbor out, then leaves; the panel goes away
    let click = |app: &mut App, pick: PartyRow| {
        let row = character::party_rows(&app.game).iter().position(|r| *r == pick).expect("the row");
        let (x0, y0, w, _) = RESERVE_BOX;
        app.event(Event::Click { x: x0 + w - 2.0 * ACTION_COLUMN + 10.0, y: y0 + 24.0 + row as f32 * ROW + 3.0 });
    };
    // my own row has no "kick"
    click(&mut app, PartyRow::Member(me));
    assert!(sent(&srv, "PV").is_empty());
    click(&mut app, PartyRow::Member(NEIGHBOR_ID));
    until(&mut app, &mut t, "the neighbor out", |a| a.game.party.as_ref().unwrap().members.len() == 1);
    click(&mut app, PartyRow::Leave);
    until(&mut app, &mut t, "out of the group", |a| a.game.party.is_none() && a.ui.window.is_none());
    assert_eq!(sent(&srv, "PV"), [format!("jogo:PV{NEIGHBOR_ID}"), "jogo:PV".to_owned()]);
    let _ = std::fs::remove_dir_all(&pack);
}
