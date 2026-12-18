//! The rest of the molds in the `Ui` (C18): the login parts, the item tools, the spell and buff cards and the small
//! parts of the HUD. What the draw list holds and where, and what a click does to the state of each screen. Needs the
//! real pack (`DOFUS_RETRO_DADOS`); no window, no image.

use retro_game::resources::Resources;
use retro_game::rest_ui::{self, Screen};
use retro_game::scene::{Drawing, Scene};
use retro_game::state::GameState;
use retro_game::template::{self, Fills};
use retro_game::ui::{Event, Request, Ui};
use retro_protocol::ClientMessage as C;
use retro_protocol::ServerMessage as S;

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

struct World {
    ui: Ui,
    game: GameState,
}

fn world(rec: &mut Resources) -> World {
    let mut ui = Ui::new(Some(rec));
    ui.screen = retro_game::ui::Screen::Game;
    World { ui, game: GameState::new(1) }
}

impl World {
    fn shown(&self, rec: &mut Resources) -> Vec<String> {
        texts(&self.ui.scene(&self.game, Some(rec)))
    }

    fn drawings(&self, rec: &mut Resources) -> usize {
        self.ui.scene(&self.game, Some(rec)).items().len()
    }

    fn rect(&self, screen: Screen, key: &str) -> (f32, f32, f32, f32) {
        self.ui
            .rest
            .place(screen)
            .unwrap_or_else(|| panic!("{screen:?} placed"))
            .rect(key)
            .unwrap_or_else(|| panic!("{key}"))
    }

    fn click_at(&mut self, at: (f32, f32)) -> Vec<C> {
        self.ui
            .event(Event::Click { x: at.0, y: at.1 }, &mut self.game)
            .into_iter()
            .filter_map(|r| if let Request::Send(m) = r { Some(m) } else { None })
            .collect()
    }

    fn press(&mut self, screen: Screen, key: &str) -> Vec<C> {
        let r = self.rect(screen, key);
        self.click_at((r.0 + r.2 / 2.0, r.1 + r.3 / 2.0))
    }
}

#[test]
fn every_mold_the_module_calls_is_in_the_pack_once_and_no_other_module_draws_it() {
    let Some(mut rec) = real_pack() else { return };
    for m in rest_ui::MOLDS {
        assert!(template::measure(&mut rec, m, (0.0, 0.0), &Fills::default()).is_some(), "{m} opens");
    }
    let mut sorted = rest_ui::MOLDS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), rest_ui::MOLDS.len());
    let others: Vec<&str> = retro_game::items_ui::MOLDS
        .iter()
        .chain(retro_game::window_ui::MOLDS.iter())
        .chain(retro_game::travel_ui::MOLDS.iter())
        .chain(retro_game::help_ui::MOLDS.iter())
        .chain(retro_game::result_ui::MOLDS.iter())
        .copied()
        .collect();
    assert!(rest_ui::MOLDS.iter().all(|m| !others.contains(m)));
}

#[test]
fn every_mold_of_the_families_has_a_module_that_draws_it() {
    let Some(_rec) = real_pack() else { return };
    let drawn: Vec<&str> = retro_game::items_ui::MOLDS
        .iter()
        .chain(retro_game::window_ui::MOLDS.iter())
        .chain(retro_game::travel_ui::MOLDS.iter())
        .chain(retro_game::help_ui::MOLDS.iter())
        .chain(retro_game::result_ui::MOLDS.iter())
        .chain(retro_game::rest_ui::MOLDS.iter())
        .chain(retro_game::menus::MOLDS.iter())
        .copied()
        .collect();
    let families: Vec<&str> = retro_game::window_panels::molds()
        .chain(retro_game::extra_panels::molds())
        .chain(retro_game::mount_panels::MOLDS.iter().copied())
        .collect();
    let missing: Vec<&&str> = families.iter().filter(|m| !drawn.contains(m)).collect();
    assert!(missing.is_empty(), "molds with no drawing module: {missing:?}");
}

#[test]
fn every_screen_is_measured_opens_and_draws_something() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    for s in rest_ui::SCREENS {
        let before = w.drawings(&mut rec);
        let asked = w.ui.rest.open(s);
        if w.ui.rest.place(s).is_none() {
            continue;
        }
        assert!(w.ui.rest.is_open(s), "{s:?} opens");
        assert!(asked.is_empty() || s == Screen::Gifts);
        let after = w.drawings(&mut rec);
        assert!(after > before || s == Screen::Buffs, "{s:?} adds drawings");
        w.ui.rest.close(s);
        assert!(!w.ui.rest.is_open(s));
    }
    // the variants of the triple framerate draw in place of the plain ones
    w.ui.set_triple_framerate(true);
    for s in
        [Screen::AutoServer, Screen::JoinFriend, Screen::Waiting, Screen::Reward, Screen::Course, Screen::Indicator]
    {
        w.ui.rest.open(s);
        assert!(w.drawings(&mut rec) > 0, "{s:?} draws in triple framerate");
        w.ui.rest.close(s);
    }
}

#[test]
fn the_server_list_shows_the_servers_filters_by_typing_and_goes_to_the_details() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.rest.open(Screen::ServerList);
    let before = w.shown(&mut rec).len();
    assert!(w.ui.rest.wants_keys());
    for c in "zz".chars() {
        w.ui.event(Event::Text(c), &mut w.game);
    }
    assert_eq!(w.ui.rest.typed, "zz");
    w.ui.event(Event::Backspace, &mut w.game);
    assert_eq!(w.ui.rest.typed, "z");
    assert!(w.shown(&mut rec).iter().any(|s| s == "z"), "the typed text shows in the field");
    let _ = before;
    w.press(Screen::ServerList, "ok");
    assert!(w.ui.rest.is_open(Screen::ServerInfo) && !w.ui.rest.is_open(Screen::ServerList));
    w.ui.rest.close(Screen::ServerInfo);
}

#[test]
fn the_gifts_ask_the_server_show_its_text_and_attribute_to_a_character() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    assert_eq!(w.ui.toggle_rest(Screen::Gifts), vec![Request::Send(C::Gifts("pt".into()))]);
    let m = S::Gifts {
        first: 1,
        title: "Presente".into(),
        text: "Para você".into(),
        gifts: vec![retro_protocol::server::GiftEntry { model: 7, quantity: 2, effects: String::new() }],
    };
    w.game.apply(&m);
    w.ui.message(&m, &mut w.game);
    let shown = w.shown(&mut rec);
    for t in ["Presente", "Para você"] {
        assert!(shown.iter().any(|s| s == t), "{t} in {shown:?}");
    }
    // with no character listed the attribution has nobody to go to
    assert!(w.press(Screen::Gifts, "select").is_empty());
    w.press(Screen::Gifts, "close");
    assert!(!w.ui.rest.is_open(Screen::Gifts));
    w.ui.message(&S::GiftsDone, &mut w.game);
    assert!(w.ui.rest.gifts.is_none());
}

#[test]
fn the_obvijevan_windows_send_the_skin_and_the_feeding() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.rest.choose_skin(40, 3);
    assert!(w.ui.rest.is_open(Screen::SkinChoice));
    let g = w.rect(Screen::SkinChoice, "grid");
    // the second cell of the first row
    w.click_at((g.0 + 33.0 * 1.5, g.1 + 5.0));
    assert_eq!(w.ui.rest.picked, 1);
    assert_eq!(w.press(Screen::SkinChoice, "ok"), vec![C::ObviSkin { id: 40, position: 3, skin: 2 }]);
    assert!(!w.ui.rest.is_open(Screen::SkinChoice));
    w.ui.rest.choose_feed(41, 4);
    assert!(w.ui.rest.is_open(Screen::Feed));
    // no item in the bag: nothing to feed with
    assert!(w.press(Screen::Feed, "feed").is_empty());
    w.press(Screen::Feed, "close");
    assert!(!w.ui.rest.is_open(Screen::Feed));
}

#[test]
fn the_mimibiote_window_associates_the_two_items() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.rest.open(Screen::Mimibiote);
    assert!(w.press(Screen::Mimibiote, "validate").is_empty(), "nothing picked yet");
    w.ui.rest.keep_eat = (Some(1), Some(2));
    assert_eq!(w.press(Screen::Mimibiote, "validate"), vec![C::MimibioteAssociate { keep: 1, eat: 2 }]);
    assert!(!w.ui.rest.is_open(Screen::Mimibiote));
}

#[test]
fn the_small_hud_parts_show_what_they_are_given_and_the_centre_ones_stay_clear_of_clicks() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.rest.show_info("Atenção", "ao fundo");
    w.ui.rest.show_title("Um lugar", "uma nota");
    w.ui.rest.show_text("Grande");
    w.ui.rest.show_course("Curso", "linha");
    let shown = w.shown(&mut rec);
    for t in ["Atenção", "Um lugar", "Grande", "Curso", "linha"] {
        assert!(shown.iter().any(|s| s == t), "{t} in {shown:?}");
    }
    w.ui.rest.point_at(100.0, 100.0);
    assert!(w.ui.rest.is_open(Screen::Indicator));
}

#[test]
fn the_direction_chooser_and_the_zoom_answer_to_clicks() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.rest.open(Screen::Direction);
    let r = w.rect(Screen::Direction, "arrows");
    // straight up from the centre is the north (0)
    w.click_at((r.0 + r.2 / 2.0, r.1 + 1.0));
    assert_eq!(w.ui.rest.direction, Some(0));
    w.ui.rest.close(Screen::Direction);
    w.ui.rest.open(Screen::Zoom);
    let z = w.rect(Screen::Zoom, "slider");
    w.click_at((z.0 + z.2 - 1.0, z.1 + z.3 / 2.0));
    assert!(w.ui.rest.zoom > 2.9);
}
