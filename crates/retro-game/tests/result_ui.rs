//! The end of fight screens, the options bar, the list of the fights of the map and the conquest window in the `Ui`
//! (C18): what the draw list holds and where, and what a click does to the state of each screen. Needs the real pack
//! (`DOFUS_RETRO_DADOS`); no window, no image.

use retro_game::fight::FightState;
use retro_game::resources::Resources;
use retro_game::result_ui::{self, Screen};
use retro_game::scene::{Drawing, Scene};
use retro_game::state::GameState;
use retro_game::template::{self, Fills};
use retro_game::ui::{Event, Request, Ui};
use retro_protocol::fight::{FightDetails, FightJoin, FightListing, TeamListing};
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

fn join() -> FightJoin {
    FightJoin { state: 2, cancel_button: true, duel: false, spectator: false, time_ms: 0, kind: 4 }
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
            .results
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

    /// A fight of mine (5) that ended with the lines of the server end text.
    fn end_fight(&mut self, raw: &str) {
        let mut f = FightState::new(join(), 5);
        f.apply(&S::ChallengeShown { challenge: 1, rest: String::new() }, 0);
        f.apply(&S::ChallengeResult { challenge: 1, met: true }, 0);
        f.apply(&S::FightEnded { duration_ms: Some(125_000), raw: raw.into() }, 0);
        self.game.fight = Some(f);
        self.ui.results.sync(&self.game);
    }
}

const WIN: &str = "125000|5|0|2;5;Ana;40;21;0;1000;1400;2000;250;;;;120|2;6;Bia;38;21;0;900;950;1500;250;;;;80|2;7;Cris;30;21;1;100;100;500;;;;;|";

#[test]
fn every_mold_the_module_calls_is_in_the_pack_once() {
    let Some(mut rec) = real_pack() else { return };
    let families: Vec<&str> = retro_game::extra_panels::molds().collect();
    for m in result_ui::MOLDS {
        assert!(template::measure(&mut rec, m, (0.0, 0.0), &Fills::default()).is_some(), "{m} opens");
        assert!(
            families.contains(&m) || retro_game::fight_options::MOLDS.contains(&m) || m == "UI_Conquest",
            "{m} is a known mold"
        );
    }
    let mut sorted = result_ui::MOLDS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), result_ui::MOLDS.len());
    let others: Vec<&str> = retro_game::items_ui::MOLDS
        .iter()
        .chain(retro_game::window_ui::MOLDS.iter())
        .chain(retro_game::travel_ui::MOLDS.iter())
        .chain(retro_game::help_ui::MOLDS.iter())
        .copied()
        .collect();
    assert!(result_ui::MOLDS.iter().all(|m| !others.contains(m)));
}

#[test]
fn the_end_of_a_fight_opens_the_result_with_winners_losers_experience_kamas_and_challenges() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let before = w.drawings(&mut rec);
    w.end_fight(WIN);
    assert!(w.ui.results.is_open(Screen::Result), "the result opens by itself");
    assert!(!w.ui.results.is_open(Screen::GameOver), "I won");
    assert!(w.drawings(&mut rec) > before);
    let shown = w.shown(&mut rec);
    for t in [
        "Ana",
        "Bia",
        "Cris",
        "+250",
        "+120",
        "+80",
        "Nível",
        "Kamas",
        "Vencedores",
        "Derrotados",
        "Desafios: 1 de 1 cumpridos",
    ] {
        assert!(shown.iter().any(|s| s.contains(t)), "{t} in {shown:?}");
    }
    assert!(shown.iter().any(|s| s.contains("2 min 5 s")), "the duration: {shown:?}");
}

#[test]
fn the_result_minimizes_to_the_strip_comes_back_and_closes_for_good() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.end_fight(WIN);
    assert!(w.press(Screen::Result, "minimize").is_empty());
    assert!(w.ui.results.is_open(Screen::ResultLight) && !w.ui.results.is_open(Screen::Result));
    let shown = w.shown(&mut rec);
    assert!(shown.iter().any(|s| s.contains("+250")), "my gains stay on the strip: {shown:?}");
    w.press(Screen::ResultLight, "maximize");
    assert!(w.ui.results.is_open(Screen::Result));
    w.press(Screen::Result, "close");
    assert!(!w.ui.results.any_open());
    // the end text is still in the state: the result does not come back
    w.ui.results.sync(&w.game);
    assert!(!w.ui.results.any_open());
    // the fight leaving the state and a new one ending opens it again
    w.game.fight = None;
    w.ui.results.sync(&w.game);
    w.end_fight(WIN);
    assert!(w.ui.results.is_open(Screen::Result));
}

#[test]
fn a_defeat_opens_the_game_over_screen_first_and_any_click_dismisses_it() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.end_fight("9000|5|0|2;5;Ana;40;21;1;1000;1000;2000;;;;;|2;8;Dan;30;21;0;100;110;500;40;;;;5|");
    assert!(w.ui.results.is_open(Screen::GameOver));
    assert!(w.shown(&mut rec).iter().any(|s| s == "Continuar"));
    assert!(w.click_at((1.0, 1.0)).is_empty());
    assert!(!w.ui.results.is_open(Screen::GameOver));
    assert!(w.ui.results.is_open(Screen::Result), "the result stays under it");
}

#[test]
fn an_alignment_fight_draws_the_honor_table() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.end_fight("9000|5|0|2;5;Ana;40;21;0;100;150;300;50;3;2;0;;100;0;0;0;|");
    assert!(w.ui.results.is_open(Screen::Result));
    let shown = w.shown(&mut rec);
    assert!(shown.iter().any(|s| s == "Honra"), "the honor column: {shown:?}");
}

#[test]
fn the_options_bar_shows_in_a_fight_and_each_button_asks_the_server() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let none = w.drawings(&mut rec);
    w.game.fight = Some(FightState::new(join(), 5));
    assert!(w.drawings(&mut rec) > none, "the bar draws in the placement");
    assert_eq!(w.press(Screen::Options, "joiners"), vec![C::FightBlockJoiners]);
    assert_eq!(w.press(Screen::Options, "party"), vec![C::FightPartyOnly]);
    assert_eq!(w.press(Screen::Options, "help"), vec![C::FightAskHelp]);
    assert_eq!(w.press(Screen::Options, "spectators"), vec![C::FightBlockSpectators]);
    // the tactic mode lives in the client only
    assert!(w.press(Screen::Options, "tactic").is_empty());
    assert!(w.ui.results.tactic_mode);
    // the server turning an option on changes the face the bar draws
    let up = retro_game::fight_options::buttons(&w.game.fights, 5)[0].1;
    w.game.apply(&S::FightOption { on: true, option: 'A', owner: 5 });
    let down = retro_game::fight_options::buttons(&w.game.fights, 5)[0].1;
    assert_ne!(up, down);
    // the variants of the triple framerate draw in their place
    w.ui.set_triple_framerate(true);
    assert!(w.drawings(&mut rec) > none);
    // out of the fight the bar is gone
    w.game.fight = None;
    w.click_at((1.0, 1.0));
    assert_eq!(w.drawings(&mut rec), none);
}

#[test]
fn the_fights_of_the_map_list_pick_show_who_is_in_and_join() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let asked = w.ui.toggle_results(Screen::Fights);
    assert_eq!(asked, vec![Request::Send(C::FightList)]);
    assert!(w.shown(&mut rec).iter().any(|s| s == "Nenhuma luta neste mapa."));
    let team = |size| TeamListing { kind: 0, alignment: -1, size };
    w.game.apply(&S::FightList(vec![
        FightListing { id: 11, started: None, teams: [team(2), team(1)] },
        FightListing { id: 12, started: Some(5), teams: [team(1), team(1)] },
    ]));
    // a click on the first row asks who is in it
    let r = w.rect(Screen::Fights, "fights");
    assert_eq!(w.click_at((r.0 + 20.0, r.1 + 5.0)), vec![C::FightDetails(11)]);
    w.game.apply(&S::FightDetails(FightDetails {
        id: 11,
        teams: [vec![("Ana".into(), 40), ("Bia".into(), 38)], vec![("Cris".into(), 30)]],
    }));
    let shown = w.shown(&mut rec);
    for t in ["Ana", "Bia", "Cris", "38", "Luta 11 (em preparação): 2 contra 1", "Entrar"] {
        assert!(shown.iter().any(|s| s == t), "{t} in {shown:?}");
    }
    assert_eq!(w.press(Screen::Fights, "join"), vec![C::JoinFight(11)]);
    // a fight that began cannot be joined
    assert_eq!(w.click_at((r.0 + 20.0, r.1 + 25.0 + 5.0)), vec![C::FightDetails(12)]);
    assert!(w.press(Screen::Fights, "join").is_empty());
    w.press(Screen::Fights, "close2");
    assert!(!w.ui.results.is_open(Screen::Fights));
}

#[test]
fn the_conquest_window_follows_the_alignment_and_its_tabs_ask_the_server() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let asked = w.ui.toggle_results(Screen::Conquest);
    assert_eq!(asked, vec![Request::Send(C::ConquestBonus)]);
    let shown = w.shown(&mut rec);
    for t in ["Conquista", "Estatísticas", "Zonas", "Participar", "Lado:", "Grau:", "Você ainda não escolheu um lado."]
    {
        assert!(shown.iter().any(|s| s == t), "{t} in {shown:?}");
    }
    assert_eq!(w.press(Screen::Conquest, "zones"), vec![C::ConquestBalance, C::ConquestWorld('V')]);
    w.game.apply(&S::ConquestBalance { world: 40, area: 25 });
    assert!(w.shown(&mut rec).iter().any(|s| s.contains("40")));
    assert_eq!(w.press(Screen::Conquest, "join"), vec![C::PrismInfo]);
    assert!(w.press(Screen::Conquest, "close").is_empty());
    assert!(!w.ui.results.is_open(Screen::Conquest));
}
