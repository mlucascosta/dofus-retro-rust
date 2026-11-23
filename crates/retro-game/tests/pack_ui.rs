//! Screens drawn from the data pack (templates with parameters, program art, styles), with the synthetic pack: what
//! is drawn where, which component plays each role, clicks, the login steps (nickname, queue, deleting a character),
//! the game bar and the spell effects. The synthetic pack has its own art; only the template structure follows the
//! converter format.

use retro_data::png::Image;
use retro_game::compositor::{CpuCompositor, Painter};
use retro_game::resources::Resources;
use retro_game::state::GameState;
use retro_game::template::{self, Fill, Fills};
use retro_game::ui::{Event, Request, Role, Screen, Ui};
use retro_game::{synthetic, synthetic_ui};
use retro_protocol::ids::{CharacterId, Color, ServerId, SpriteId};
use retro_protocol::server::{CharacterSummary, ServerStatus};
use retro_protocol::{ClientMessage as C, ServerMessage as S};

fn pack(name: &str) -> (std::path::PathBuf, Resources) {
    let p = std::env::temp_dir().join(format!("retro-pack-ui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    synthetic::write_pack(&p).unwrap();
    let r = Resources::open(&p, "pt").unwrap();
    (p, r)
}

fn frame(ui: &Ui, game: &GameState, rec: &mut Resources) -> Image {
    let s = ui.scene(game, Some(&mut *rec));
    CpuCompositor::default().draw(&s, rec).clone()
}

fn at(img: &Image, x: f32, y: f32) -> [u8; 4] {
    img.point(x as u32, y as u32).unwrap()
}

fn character(id: i64, name: &str) -> CharacterSummary {
    CharacterSummary {
        id: CharacterId(id),
        name: name.into(),
        level: 3,
        sprite: SpriteId(synthetic::AVATAR_SPRITE),
        colors: [Color::NONE; 3],
        equipment: String::new(),
        merchant: false,
        server: ServerId(1),
        rest: Vec::new(),
    }
}

#[test]
fn login_screen_from_the_pack() {
    let (p, mut rec) = pack("login");
    let mut game = GameState::new(1);
    let mut ui = Ui::new(Some(&mut rec));
    let l = ui.layout(Screen::Input);
    assert_eq!(l.template.map(|t| t.0), Some("UI_Login"));
    // roles by kind and order (the text fields) and by name (the button); boxes from the component sizes
    let acc = l.widget(Role::Account).unwrap();
    assert_eq!((acc.x, acc.y, acc.w, acc.h), (108.0, 180.0, 145.0, 25.0));
    let pw = l.widget(Role::Password).unwrap();
    assert_eq!((pw.x, pw.y), (108.0, 243.0));
    let ok = l.widget(Role::Enter).unwrap();
    assert_eq!(l.path(Role::Enter), Some("_btnOK"));

    let img = frame(&ui, &game, &mut rec);
    // background: the white square of the "Rectangle" composite, scaled to the screen and tinted by the template
    assert_eq!(at(&img, 5.0, 5.0), [30, 50, 70, 255]);
    // the button skin named by its parameter, stretched to the component box (60 × 30 → the art is 60 × 30)
    assert_eq!(at(&img, ok.x + ok.w / 2.0, ok.y + ok.h / 2.0), synthetic_ui::LOGIN_BUTTON);
    // a static piece (logo)
    assert_eq!(at(&img, 320.0, 70.0), synthetic_ui::LOGO);

    // typing goes into the focused field and is drawn there in the style color
    ui.event(Event::Click { x: acc.x + 3.0, y: acc.y + 3.0 }, &mut game);
    for c in "abc".chars() {
        ui.event(Event::Text(c), &mut game);
    }
    assert_eq!(ui.account, "abc");
    let img = frame(&ui, &game, &mut rec);
    let brown = [0x51, 0x4A, 0x3C, 255];
    let inside = (acc.y as u32..(acc.y + acc.h) as u32)
        .any(|y| (acc.x as u32..(acc.x + acc.w) as u32).any(|x| img.point(x, y) == Some(brown)));
    assert!(inside, "typed text drawn in the field with the style color");
    // clicking the button connects (with account and password)
    ui.password = "x".into();
    let r = ui.event(Event::Click { x: ok.x + 2.0, y: ok.y + 2.0 }, &mut game);
    assert_eq!(r, vec![Request::ConnectLogin]);
    let _ = std::fs::remove_dir_all(&p);
}

#[test]
fn reserve_without_pack() {
    let mut game = GameState::new(1);
    let mut ui = Ui::new(None);
    let l = ui.layout(Screen::Input);
    assert!(!l.from_pack && l.template.is_none());
    let ok = l.widget(Role::Enter).unwrap();
    ui.account = "a".into();
    ui.password = "b".into();
    assert_eq!(ui.event(Event::Click { x: ok.x + 1.0, y: ok.y + 1.0 }, &mut game), vec![Request::ConnectLogin]);
    let s = ui.scene(&game, None);
    assert!(s.count() > 3, "the reserve draws plain panels");
}

#[test]
fn nested_selectors_and_composite_boxes() {
    let (p, mut rec) = pack("selectors");
    assert_eq!(template::resolve(&mut rec, "UI_Banner", "_hHeart/texto_editavel#0").as_deref(), Some("_hHeart/@14"));
    assert_eq!(template::resolve(&mut rec, "UI_Banner", "_msShortcuts/_ctr8").as_deref(), Some("_msShortcuts/_ctr8"));
    assert_eq!(template::resolve(&mut rec, "UI_Banner", "_nothing/_ctr8"), None);
    assert_eq!(template::resolve(&mut rec, "UI_Login", "TextInput#5"), None);
    let placed = template::measure(&mut rec, "UI_Banner", (0.0, 0.0), &Fills::default()).unwrap();
    let ctr8 = placed.iter().find(|x| x.path == "_msShortcuts/_ctr8").unwrap();
    // second row, first column of the spell bar, inside the bar placed at (518, 479)
    assert_eq!(ctr8.rect, (518.0, 479.0 + 7.0 + 29.0, 25.0, 25.0));
    // a hidden component is neither drawn nor placed
    let mut f = Fills::default();
    f.set("_msShortcuts", Fill::Hidden);
    let placed = template::measure(&mut rec, "UI_Banner", (0.0, 0.0), &f).unwrap();
    assert!(placed.iter().all(|x| !x.path.starts_with("_msShortcuts")));
    let _ = std::fs::remove_dir_all(&p);
}

#[test]
fn servers_characters_and_deleting() {
    let (p, mut rec) = pack("chars");
    let mut game = GameState::new(1);
    let mut ui = Ui::new(Some(&mut rec));
    ui.servers =
        vec![retro_protocol::server::ServerStatus { id: ServerId(601), state: 1, completeness: 0, can_enter: true }];
    ui.message(&S::AccountServers { subscription_ms: 0, servers: vec![(ServerId(601), 1)] }, &mut game);
    assert_eq!(ui.screen, Screen::Servers);
    let img = frame(&ui, &game, &mut rec);
    let s0 = ui.layout(Screen::Servers).widget(Role::Slot(0)).unwrap();
    assert_eq!(at(&img, s0.x + 2.0, s0.y + 10.0), synthetic_ui::SLOT_BACK, "server 1 shows its card");
    let s1 = ui.layout(Screen::Servers).widget(Role::Slot(1));
    // slot 2 has no server: its card is hidden and the "empty" clip shows
    if let Some(s1) = s1 {
        assert_eq!(at(&img, s1.x + 2.0, s1.y + 10.0), [50, 50, 60, 255]);
    }
    let sel = ui.layout(Screen::Servers).widget(Role::Enter).unwrap();
    let r = ui.event(Event::Click { x: sel.x + 1.0, y: sel.y + 1.0 }, &mut game);
    assert_eq!(r, vec![Request::Send(C::SelectServer(ServerId(601)))]);

    ui.message(
        &S::CharacterList { subscription_ms: 0, characters: vec![character(7, "Alfa"), character(8, "Beta")] },
        &mut game,
    );
    assert_eq!(ui.screen, Screen::Characters);
    let l = ui.layout(Screen::Characters);
    let slot1 = l.widget(Role::Slot(1)).unwrap();
    ui.event(Event::Click { x: slot1.x + 2.0, y: slot1.y + 2.0 }, &mut game);
    assert_eq!(ui.selected, 1);
    let img = frame(&ui, &game, &mut rec);
    assert_eq!(at(&img, slot1.x, slot1.y + slot1.h / 2.0), [255, 230, 140, 255], "selected slot framed");
    // the character picture: the avatar sprite in the slot viewer
    assert!(img.rgba.chunks(4).any(|p| p == [200, 200, 200, 255]), "sprite drawn in the slot");
    // deleting: first click asks, second sends
    let del = l.widget(Role::SlotDelete(0)).unwrap();
    let click = |ui: &mut Ui, game: &mut GameState| ui.event(Event::Click { x: del.x + 1.0, y: del.y + 1.0 }, game);
    assert!(click(&mut ui, &mut game).is_empty());
    assert!(ui.notice.as_deref().unwrap().contains("Alfa"));
    assert_eq!(
        click(&mut ui, &mut game),
        vec![Request::Send(C::DeleteCharacter { id: CharacterId(7), answer: String::new() })]
    );
    ui.message(&S::DeletionRefused, &mut game);
    assert!(ui.notice.as_deref().unwrap().contains("não foi apagado"));
    // back to the login closes the connection
    let back = l.widget(Role::Back).unwrap();
    assert_eq!(ui.event(Event::Click { x: back.x + 1.0, y: back.y + 1.0 }, &mut game), vec![Request::Disconnect]);
    assert_eq!(ui.screen, Screen::Input);
    let _ = std::fs::remove_dir_all(&p);
}

#[test]
fn nickname_queue_and_refusals() {
    let (p, mut rec) = pack("nick");
    let mut game = GameState::new(1);
    let mut ui = Ui::new(Some(&mut rec));
    ui.message(&S::AccountRefused { reason: 'r', detail: String::new() }, &mut game);
    assert_eq!(ui.screen, Screen::Nickname);
    assert_eq!(ui.layout(Screen::Nickname).template.map(|t| t.0), Some("UI_ChooseNickName"));
    for c in "Apelido".chars() {
        ui.event(Event::Text(c), &mut game);
    }
    assert_eq!(ui.event(Event::Confirm, &mut game), vec![Request::Send(C::ChooseNickname("Apelido".into()))]);
    assert_eq!(C::ChooseNickname("Apelido".into()).write(), "Apelido");
    ui.message(&S::AccountRefused { reason: 's', detail: String::new() }, &mut game);
    assert_eq!(ui.screen, Screen::Nickname);
    assert!(ui.notice.as_deref().unwrap().starts_with("Apelido inválido"));
    // queue: position above zero shows the queue screen with the text in its label
    ui.message(&S::Queue(vec!["3".into(), "10".into(), "0".into(), "1".into(), "-1".into()]), &mut game);
    assert_eq!((ui.screen, ui.queue), (Screen::Queue, Some((3, 10))));
    let img = frame(&ui, &game, &mut rec);
    assert!(img.rgba.chunks(4).any(|p| p == [255, 255, 255, 255]), "queue text drawn");
    ui.message(&S::Queue(vec!["0".into(), "0".into()]), &mut game);
    let leave = ui.layout(Screen::Queue).widget(Role::Back).unwrap();
    assert_eq!(ui.event(Event::Click { x: leave.x + 1.0, y: leave.y + 1.0 }, &mut game), vec![Request::Disconnect]);
    // refusals with detail, in Portuguese
    ui.message(&S::AccountRefused { reason: 'k', detail: "1|2|3".into() }, &mut game);
    assert_eq!(ui.notice.as_deref(), Some("Conta banida por 1 dia(s), 2 hora(s) e 3 minuto(s)."));
    ui.message(&S::AccountRefused { reason: 'm', detail: String::new() }, &mut game);
    assert!(ui.notice.as_deref().unwrap().contains("manutenção"));
    assert_eq!(ui.screen, Screen::Input);
    let _ = std::fs::remove_dir_all(&p);
}

#[test]
fn game_bar_from_the_pack() {
    let (p, mut rec) = pack("bar");
    let mut game = GameState::new(1);
    let mut ui = Ui::new(Some(&mut rec));
    ui.screen = Screen::Game;
    let l = ui.layout(Screen::Game);
    assert_eq!(l.template.map(|t| t.0), Some("UI_Banner"));
    for r in [Role::ChatInput, Role::ChatLog, Role::Life, Role::Ap, Role::Mp, Role::EndTurn, Role::Shortcut(14)] {
        assert!(l.path(r).is_some(), "{r:?} bound");
    }
    // the bar draws over an empty map area too (no map yet: only the UI)
    let mut s = retro_game::scene::Scene::new(742, 556, [0, 0, 0, 255]);
    let placed = template::draw(&mut s, &mut rec, "UI_Banner", (0.0, 0.0), &Fills::default(), 0).unwrap();
    let img = CpuCompositor::default().draw(&s, &mut rec).clone();
    let t = synthetic_ui::BANNER_TINT;
    assert_eq!(at(&img, 700.0, 550.0), [t[0], t[1], t[2], 255], "banner background tinted");
    let stats = placed.iter().find(|x| x.path == "_btnStatsJob").unwrap();
    let (x, y, w, h) = stats.rect;
    assert_eq!(at(&img, x + 2.0, y + h / 2.0), synthetic_ui::ROUND_BUTTON, "round skin");
    assert_eq!(at(&img, x + w / 2.0, y + h / 2.0), synthetic_ui::ICON, "icon centered on the button");
    // a bar button opens its window
    let w = l.widget(Role::OpenSpells).unwrap();
    ui.event(Event::Click { x: w.x + 2.0, y: w.y + 2.0 }, &mut game);
    assert!(ui.window.as_ref().is_some_and(|w| w.kind == retro_game::windows::Kind::Spells), "spells window opens");
    let _ = std::fs::remove_dir_all(&p);
}

#[test]
fn spell_effect_plays_and_ends() {
    let (p, mut rec) = pack("effect");
    let mut game = GameState::new(1);
    game.apply(&S::read("GA;300;1;1,200,900,1,").unwrap());
    assert_eq!(game.effects.len(), 1);
    assert_eq!((game.effects[0].animation, game.effects[0].to), (900, 200));
    // 6 frames at 12 per second, end event on frame 5: still playing at 200 ms, gone at 500 ms
    game.advance(&mut rec, 200);
    assert_eq!(game.effects.len(), 1);
    game.advance(&mut rec, 500);
    assert!(game.effects.is_empty(), "the end event removes the effect");
    // an animation the pack does not have ends at once
    game.apply(&S::read("GA;300;1;1,200,4242,1,").unwrap());
    game.advance(&mut rec, 520);
    assert!(game.effects.is_empty());
    let _ = std::fs::remove_dir_all(&p);
}

#[test]
fn login_hides_the_registrar_offer() {
    let (p, mut rec) = pack("registrar");
    // the label is the ninth of the template's labels: the path of "Label#8" is whatever the pack names it
    let label = template::resolve(&mut rec, "UI_Login", "Label#8").unwrap();
    let ui = Ui::new(Some(&mut rec));
    let l = ui.layout(Screen::Input);
    // the band and its label are the website's sign-up offer: hidden, and their text is not drawn
    assert!(l.hidden.iter().any(|h| h == "_mcSubscribe"));
    assert!(l.hidden.contains(&label));
    assert!(!l.labels.iter().any(|(_, t)| t == "Registrar"));
    let _ = std::fs::remove_dir_all(&p);
}

#[test]
fn servers_are_chosen_by_the_card_box() {
    const MARK: [u8; 4] = [255, 230, 140, 255];
    let (p, mut rec) = pack("servers-click");
    let mut game = GameState::new(1);
    let mut ui = Ui::new(Some(&mut rec));
    // the server that is up comes first, whatever the order it arrives in
    let statuses = vec![
        ServerStatus { id: ServerId(602), state: 0, completeness: 0, can_enter: false },
        ServerStatus { id: ServerId(601), state: 1, completeness: 0, can_enter: true },
        ServerStatus { id: ServerId(603), state: 0, completeness: 0, can_enter: false },
    ];
    ui.message(&S::ServerStatuses(statuses), &mut game);
    ui.message(&S::AccountServers { subscription_ms: 0, servers: vec![(ServerId(601), 1)] }, &mut game);
    assert_eq!(ui.screen, Screen::Servers);
    // the one server that is up is marked as the screen opens
    assert_eq!(ui.selected, 0);
    let card = |ui: &Ui, r: Role| ui.layout(Screen::Servers).widget(r).unwrap();
    let c0 = card(&ui, Role::Slot(0));
    let img = frame(&ui, &game, &mut rec);
    assert_eq!(at(&img, c0.x, c0.y + c0.h / 2.0), MARK, "marked on open");

    // the middle of the box of the second card (closed, so not enterable) selects it and moves the mark
    let c1 = card(&ui, Role::Slot(1));
    ui.event(Event::Click { x: c1.x + c1.w / 2.0, y: c1.y + c1.h / 2.0 }, &mut game);
    assert_eq!(ui.selected, 1);
    let img = frame(&ui, &game, &mut rec);
    assert_eq!(at(&img, c1.x, c1.y + c1.h / 2.0), MARK, "the mark follows the click");
    assert_ne!(at(&img, c0.x, c0.y + c0.h / 2.0), MARK, "the first card is no longer marked");

    // the name line of the first card selects it too
    let name0 = card(&ui, Role::SlotName(0));
    ui.event(Event::Click { x: name0.x + 2.0, y: name0.y + 2.0 }, &mut game);
    assert_eq!(ui.selected, 0);

    // an empty card (slot 4 has no server) does not take the choice away
    let c4 = card(&ui, Role::Slot(4));
    ui.event(Event::Click { x: c4.x + c4.w / 2.0, y: c4.y + c4.h / 2.0 }, &mut game);
    assert_eq!(ui.selected, 0, "empty card keeps the choice");

    // "Selecionar" sends the marked server
    let enter = card(&ui, Role::Enter);
    let r = ui.event(Event::Click { x: enter.x + 1.0, y: enter.y + 1.0 }, &mut game);
    assert_eq!(r, vec![Request::Send(C::SelectServer(ServerId(601)))]);
    let _ = std::fs::remove_dir_all(&p);
}
