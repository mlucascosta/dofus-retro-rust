//! The chat, main menu, options, shortcuts and door code in the `Ui` (C18): what the draw list holds and where, and
//! what a click does to the state of each screen. Needs the real pack (`DOFUS_RETRO_DADOS`); no window, no image.

use retro_game::menus::{Control, Kind};
use retro_game::resources::Resources;
use retro_game::scene::{Drawing, Scene};
use retro_game::state::{ChatLine, GameState};
use retro_game::ui::{Event, Request, Screen, Ui};
use retro_protocol::ClientMessage as C;

fn real_pack() -> Option<Resources> {
    let pack = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return None;
    }
    Resources::open(&pack, "pt").ok()
}

fn texts(s: &Scene) -> Vec<String> {
    s.items()
        .into_iter()
        .filter_map(|(_, d)| match d {
            Drawing::Label { text, .. } | Drawing::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn line(channel: &str, name: &str, text: &str) -> ChatLine {
    ChatLine { channel: channel.into(), name: name.into(), text: text.into() }
}

fn centre(r: (f32, f32, f32, f32)) -> (f32, f32) {
    (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)
}

fn click(ui: &mut Ui, game: &mut GameState, at: (f32, f32)) -> Vec<Request> {
    ui.event(Event::Click { x: at.0, y: at.1 }, game)
}

fn game_ui(rec: &mut Resources) -> (Ui, GameState) {
    let mut ui = Ui::new(Some(rec));
    ui.screen = Screen::Game;
    (ui, GameState::new(1))
}

#[test]
fn the_chat_shows_the_lines_its_filters_let_through_and_a_filter_button_flips_one() {
    let Some(mut rec) = real_pack() else { return };
    let (mut ui, mut game) = game_ui(&mut rec);
    assert!(ui.menus.draws_chat(), "the pack has the chat mold");
    game.chat.push(line("", "Ana", "hello map"));
    game.chat.push(line(":", "Bia", "selling things"));
    game.chat.push(line("%", "Cao", "guild talk"));
    let shown = |ui: &Ui, game: &GameState, rec: &mut Resources| texts(&ui.scene(game, Some(rec))).join("\n");
    let all = shown(&ui, &game, &mut rec);
    assert!(all.contains("Ana: hello map") && all.contains("Cao: guild talk"));
    assert!(!all.contains("selling things"), "the trade channel starts off");
    // the trade filter button: pressing it turns the channel on, asks the server, and the line shows
    let button = ui.menus.layout(Kind::Chat).unwrap().rect(Control::ChatFilter(7)).expect("filter 7 has a box");
    let out = click(&mut ui, &mut game, centre(button));
    assert!(out.contains(&Request::Game(retro_game::state::Output::Send(C::Channel { on: true, channel: ':' }))));
    assert!(shown(&ui, &game, &mut rec).contains("Bia: selling things"));
    // and the guild button off hides the guild line
    let button = ui.menus.layout(Kind::Chat).unwrap().rect(Control::ChatFilter(4)).unwrap();
    click(&mut ui, &mut game, centre(button));
    assert!(!shown(&ui, &game, &mut rec).contains("guild talk"));
}

#[test]
fn the_chat_is_drawn_once_not_by_the_game_bar_and_the_menus_both() {
    let Some(mut rec) = real_pack() else { return };
    let (mut ui, game) = game_ui(&mut rec);
    let mut game = game;
    game.chat.push(line("", "Ana", "only once"));
    let all = texts(&ui.scene(&game, Some(&mut rec)));
    assert_eq!(all.iter().filter(|t| t.contains("only once")).count(), 1);
    ui.menus.chat.expanded = true;
    assert_eq!(texts(&ui.scene(&game, Some(&mut rec))).iter().filter(|t| t.contains("only once")).count(), 1);
}

#[test]
fn the_main_menu_opens_the_options_and_the_options_flip_a_value_and_close() {
    let Some(mut rec) = real_pack() else { return };
    let (mut ui, mut game) = game_ui(&mut rec);
    let closed = ui.scene(&game, Some(&mut rec)).count();
    ui.toggle_menu(Kind::MainMenu);
    assert!(ui.menus.is_open(Kind::MainMenu));
    let menu = ui.scene(&game, Some(&mut rec)).count();
    assert!(menu > closed, "the main menu adds its pieces to the draw list");
    // the five icon molds sit over their buttons, inside the box of the menu
    let layout = ui.menus.layout(Kind::MainMenu).unwrap();
    let options = layout.rect(Control::MenuOptions).expect("options button");
    click(&mut ui, &mut game, centre(options));
    assert!(!ui.menus.is_open(Kind::MainMenu) && ui.menus.is_open(Kind::Options), "the options replace the menu");
    // the list rows name the options
    let t = texts(&ui.scene(&game, Some(&mut rec)));
    assert!(t.iter().any(|x| x == "Sim" || x == "Não" || x == "Ligado" || x == "Desligado"), "{t:?}");
    let list = ui.menus.layout(Kind::Options).unwrap().rect(Control::List).unwrap();
    let key = ui.menus.options.visible()[0];
    let before = ui.menus.options.get(retro_game::menus::OPTION_DEFS[key].key);
    click(&mut ui, &mut game, (list.0 + 5.0, list.1 + 5.0));
    assert_eq!(ui.menus.options.get(retro_game::menus::OPTION_DEFS[key].key), !before, "the first row flipped");
    // a tab, then the cross
    let tab = ui.menus.layout(Kind::Options).unwrap().rect(Control::Tab(1)).unwrap();
    click(&mut ui, &mut game, centre(tab));
    assert_eq!(ui.menus.options.tab, retro_game::menus::OptionTab::Audio);
    let close = ui.menus.layout(Kind::Options).unwrap().rect(Control::Confirm).unwrap();
    click(&mut ui, &mut game, centre(close));
    assert!(!ui.menus.any_open());
    assert_eq!(ui.scene(&game, Some(&mut rec)).count(), closed);
}

#[test]
fn the_quit_button_of_the_main_menu_leaves_and_a_click_outside_goes_to_the_map() {
    let Some(mut rec) = real_pack() else { return };
    let (mut ui, mut game) = game_ui(&mut rec);
    ui.toggle_menu(Kind::MainMenu);
    let quit = ui.menus.layout(Kind::MainMenu).unwrap().rect(Control::MenuQuit).unwrap();
    assert!(click(&mut ui, &mut game, centre(quit)).contains(&Request::Disconnect));
    assert!(!ui.menus.takes_click(1.0, 1.0), "a point outside every box is not the menus'");
}

#[test]
fn the_shortcuts_list_waits_for_a_key_on_a_clicked_row_and_the_door_code_takes_symbols() {
    let Some(mut rec) = real_pack() else { return };
    let (mut ui, mut game) = game_ui(&mut rec);
    ui.toggle_menu(Kind::Shortcuts);
    let list = ui.menus.layout(Kind::Shortcuts).unwrap().rect(Control::List).unwrap();
    let rows = ui.menus.shortcuts.as_ref().unwrap().rows().len();
    assert!(rows > 5, "the lang gave the groups and the actions");
    // the first row is a heading, the second an action: clicking it makes the row wait
    click(&mut ui, &mut game, (list.0 + 5.0, list.1 + 20.0 + 5.0));
    assert!(ui.menus.shortcuts.as_ref().unwrap().capturing.is_some());
    assert!(texts(&ui.scene(&game, Some(&mut rec))).iter().any(|t| t == retro_game::texts::SHORTCUT_WAITING));
    ui.toggle_menu(Kind::Shortcuts);
    ui.toggle_menu(Kind::KeyCode);
    let layout = ui.menus.layout(Kind::KeyCode).unwrap();
    let five = layout.rect(Control::Symbol(5)).unwrap();
    click(&mut ui, &mut game, centre(five));
    assert_eq!(ui.menus.key_code.shown(), "5_______");
    assert!(texts(&ui.scene(&game, Some(&mut rec))).iter().any(|t| t == "5_______"));
    let none = ui.menus.layout(Kind::KeyCode).unwrap().rect(Control::NoCode).unwrap();
    click(&mut ui, &mut game, centre(none));
    assert!(!ui.menus.is_open(Kind::KeyCode), "no code closes the window");
}

#[test]
fn each_screen_is_a_mold_that_draws_into_the_scene() {
    let Some(mut rec) = real_pack() else { return };
    let (mut ui, game) = game_ui(&mut rec);
    let base = ui.scene(&game, Some(&mut rec)).count();
    for kind in [Kind::MainMenu, Kind::Options, Kind::Shortcuts, Kind::KeyCode] {
        ui.toggle_menu(kind);
        assert!(ui.menus.is_open(kind), "{kind:?} opens");
        assert!(ui.scene(&game, Some(&mut rec)).count() > base, "{kind:?} draws");
        ui.toggle_menu(kind);
    }
    ui.menus.chat.smileys_open = true;
    assert!(ui.scene(&game, Some(&mut rec)).count() > base, "the smiley panel draws");
}

#[test]
fn the_collapsed_chat_sits_in_the_banner_not_above_it() {
    let Some(mut rec) = real_pack() else { return };
    let (ui, _) = game_ui(&mut rec);
    let layout = ui.menus.layout(Kind::Chat).expect("chat layout");
    // the banner places the chat mold at y 432; the smiley panel that sticks out above must not move it up
    assert!((layout.origin.1 - 432.05).abs() < 0.5, "chat origin {:?}", layout.origin);
    assert!(layout.origin.0.abs() < 0.5);
}

#[test]
fn the_map_name_is_not_drawn_twice_or_under_the_map_controls() {
    let Some(mut rec) = real_pack() else { return };
    let (ui, mut game) = game_ui(&mut rec);
    let m = retro_game::synthetic::maps().remove(0);
    let grid = retro_game::grid::Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    game.map = Some(retro_game::state::CurrentMap { id: m.plain.id, plain: m.plain, grid });
    let at_corner = |s: &Scene| {
        s.items().into_iter().any(|(_, d)| matches!(d, Drawing::Text { x, y, .. } if *x < 100.0 && *y < 12.0))
    };
    // out of a fight the `UI_MapInfos` mold shows the name: no second line in the corner where the controls sit
    assert!(!at_corner(&ui.scene(&game, Some(&mut rec))));
}

#[test]
fn the_heart_and_the_circle_of_the_bar_are_drawn_over_the_chat_mold() {
    let Some(mut rec) = real_pack() else { return };
    let (ui, game) = game_ui(&mut rec);
    let scene = ui.scene(&game, Some(&mut rec));
    let items = scene.items();
    let chat_top = items.iter().filter(|(o, _)| o.depth == 2).count();
    // the parts of the bar above the chat come in a pass of their own, after the chat's items in the draw order
    let over: Vec<usize> =
        items.iter().enumerate().filter(|(_, (o, _))| o.depth == 3).map(|(i, _)| i).collect();
    assert!(chat_top > 0 && over.len() > 5, "chat items {chat_top}, bar items over it {}", over.len());
    let last_chat = items.iter().rposition(|(o, _)| o.depth == 2).unwrap();
    assert!(over.iter().filter(|i| **i > last_chat).count() > 5);
}
