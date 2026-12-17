//! The fight options and the list of the fights of the map in the client state, and the templates of the real pack
//! (skipped without `DOFUS_RETRO_DADOS`) that the model names.

use retro_game::fight_options::*;
use retro_game::state::{GameState, Output};
use retro_protocol::{ClientMessage as C, ServerMessage as S};

fn feed(g: &mut GameState, raw: &str) -> Vec<Output> {
    g.apply(&S::read(raw).unwrap())
}

fn sent(out: Vec<Output>) -> Vec<C> {
    out.into_iter()
        .filter_map(|o| match o {
            Output::Send(m) => Some(m),
            _ => None,
        })
        .collect()
}

#[test]
fn the_list_and_the_details_of_the_fights_are_kept_and_shown_as_lines() {
    let mut g = GameState::new(1);
    assert_eq!(sent(g.ask_fights()), [C::FightList]);
    feed(&mut g, "fL3;-1;0,0,2;1,0,3|4;1700000;0,0,1;0,0,1");
    assert_eq!(g.fights.list.len(), 2);
    let lines = fight_lines(&g);
    assert_eq!(lines[0], "Luta 3 (em preparação): 2 contra 3");
    assert_eq!(lines[1], "Luta 4 (em andamento): 1 contra 1");
    assert_eq!(details_of(3), C::FightDetails(3));
    feed(&mut g, "fD3|Ana~12;|42~5;");
    assert_eq!(g.fights.details.as_ref().unwrap().teams[1], vec![("42".to_owned(), 5)]);
    feed(&mut g, "fL");
    assert!(g.fights.list.is_empty(), "a new list replaces the old one");
}

#[test]
fn an_option_is_on_for_the_chief_that_set_it_and_its_button_shows_the_state() {
    let mut g = GameState::new(1);
    assert_eq!(buttons(&g.fights, 7)[0], (Option4::BlockJoiners, "UI_FightOptionBlockJoinerUp"));
    feed(&mut g, "Go+A7");
    feed(&mut g, "Go+H7");
    assert!(g.fights.is_on(7, Option4::BlockJoiners) && g.fights.is_on(7, Option4::AskHelp));
    assert!(!g.fights.is_on(8, Option4::BlockJoiners), "another chief");
    let shown: Vec<&str> = buttons(&g.fights, 7).into_iter().map(|b| b.1).collect();
    assert_eq!(
        shown,
        [
            "UI_FightOptionBlockJoinerDown",
            "UI_FightOptionBlockJoinerExceptPartyMemberUp",
            "UI_FightOptionNeedHelpDown",
            "UI_FightOptionBlockSpectatorUp"
        ]
    );
    feed(&mut g, "Go-A7");
    assert!(!g.fights.is_on(7, Option4::BlockJoiners));
    assert_eq!(Option4::BlockJoiners.label(), "Bloquear a entrada de outros jogadores");
}

#[test]
fn a_click_asks_the_server_and_leaving_goes_back_to_the_map() {
    let mut g = GameState::new(1);
    for (option, message) in [
        (Option4::BlockJoiners, C::FightBlockJoiners),
        (Option4::PartyOnly, C::FightPartyOnly),
        (Option4::AskHelp, C::FightAskHelp),
        (Option4::BlockSpectators, C::FightBlockSpectators),
    ] {
        assert_eq!(sent(g.toggle_fight_option(option)), [message]);
    }
    assert_eq!(sent(g.leave_fight(None)), [C::LeaveFight(None)]);
    assert_eq!(sent(g.leave_fight(Some(5))), [C::LeaveFight(Some(5))]);
    // the placement left: no fight, and the game is created again
    feed(&mut g, "GJK2|1|0|0|45000|4");
    assert!(g.fight.is_some());
    let out = feed(&mut g, "GV");
    assert!(g.fight.is_none());
    assert_eq!(sent(out), [C::CreateGame(1)]);
}

#[test]
fn the_molds_are_nineteen_and_each_state_of_each_button_is_one_of_them() {
    assert_eq!(MOLDS.len(), 19);
    let mut names = MOLDS.to_vec();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 19, "no mold twice");
    for option in OPTIONS {
        assert!(MOLDS.contains(&option.mold(true)) && MOLDS.contains(&option.mold(false)));
    }
    assert!(MOLDS.contains(&FIGHTS_MOLD));
}

#[test]
fn every_mold_opens_in_the_real_pack() {
    use retro_game::resources::Resources;
    use retro_game::template;
    let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
    let pack = std::path::PathBuf::from(pack);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return;
    }
    let mut rec = Resources::open(&pack, "pt").unwrap();
    for name in MOLDS {
        let placed = template::measure(&mut rec, name, (0.0, 0.0), &Default::default());
        assert!(placed.is_some_and(|p| !p.is_empty()), "{name}");
    }
}
