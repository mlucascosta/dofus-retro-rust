//! The alignment and conquest state of the client, driven by server messages, and the conquest window as a model; the
//! template `UI_Conquest` of the real pack (skipped without `DOFUS_RETRO_DADOS`) has the controls the model names.

use retro_game::conquest::*;
use retro_game::state::{GameState, Output};
use retro_protocol::{ClientMessage as C, ServerMessage as S};

fn feed(g: &mut GameState, raw: &str) {
    g.apply(&S::read(raw).unwrap());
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
fn the_side_the_wings_cost_and_the_conquest_answers_are_kept() {
    let mut g = GameState::new(1);
    assert_eq!((g.side, g.wings_cost), (0, None));
    feed(&mut g, "ZS2");
    assert_eq!(g.side, 2);
    feed(&mut g, "ZC1");
    assert_eq!(g.side, 1);
    feed(&mut g, "GIP125");
    assert_eq!(g.wings_cost, Some(125));
    feed(&mut g, "Cb12;40");
    feed(&mut g, "CB5,5,5;3,3,3;5,5,5");
    feed(&mut g, "CIJ-3");
    assert_eq!(g.conquest.balance, Some((12, 40)));
    assert_eq!(g.conquest.bonus, Some((5, 3)));
    assert_eq!(g.conquest.prism.as_deref(), Some("-3"));
    for text in ["CW1|1|0|a|1|0|", "CW2|1|0|b|2|0|", "CW1|1|0|c|3|0|"] {
        feed(&mut g, text);
    }
    assert_eq!(g.conquest.worlds, ["2|1|0|b|2|0|", "1|1|0|c|3|0|"], "the newest two are kept");
}

#[test]
fn the_requests_of_the_client_are_the_packets_of_the_game() {
    let mut g = GameState::new(1);
    assert_eq!(sent(g.toggle_wings('*')), [C::Wings('*')]);
    assert_eq!(sent(g.toggle_wings('-')), [C::Wings('-')]);
    assert_eq!(sent(g.ask_conquest(Tab::Stats)), [C::ConquestBonus]);
    assert_eq!(sent(g.ask_conquest(Tab::Zones)), [C::ConquestBalance, C::ConquestWorld('V')]);
    assert_eq!(sent(g.ask_conquest(Tab::Join)), [C::PrismInfo]);
    assert_eq!(sent(g.join_prism_fight()), [C::PrismJoin]);
}

#[test]
fn the_window_reads_the_sheet_and_the_answers_into_lines_of_each_tab() {
    let mut g = GameState::new(1);
    let neutral = ConquestWindow::from_state(&g, Tab::Stats);
    assert!(!neutral.is_aligned());
    assert_eq!(neutral.lines(), ["Você ainda não escolheu um lado."]);

    feed(&mut g, "As0,0,110|5|0|0|2~2,1,4,3100,1,1|55,60|10000,10000");
    let stats = ConquestWindow::from_state(&g, Tab::Stats);
    assert!(stats.is_aligned());
    assert_eq!(stats.lines(), ["Lado: 2", "Grau: 4", "Honra: 3100", "Desonra: 1", "Asas: abertas"]);

    let unknown = ConquestWindow::from_state(&g, Tab::Zones);
    assert_eq!(unknown.lines(), ["Sem informação do servidor."]);
    feed(&mut g, "Cb12;40");
    feed(&mut g, "CB5,5,5;3,3,3;5,5,5");
    let zones = ConquestWindow::from_state(&g, Tab::Zones);
    assert_eq!(
        zones.lines(),
        ["Mundo conquistado pelo seu lado: 12%", "Área conquistada pelo seu lado: 40%", "Bônus: mundo 5%, grau 3"]
    );

    let join = |g: &GameState| ConquestWindow::from_state(g, Tab::Join).lines();
    assert_eq!(join(&g), ["Sem informação do servidor."]);
    for (state, text) in [
        ("-3", "Esta sub-área não tem prisma."),
        ("-1", "O prisma desta sub-área está de pé."),
        ("-2", "O prisma desta sub-área está em luta."),
        ("0;30000;45000;7", "O prisma desta sub-área está em preparação de luta."),
    ] {
        feed(&mut g, &format!("CIJ{state}"));
        assert_eq!(join(&g), [text]);
    }
}

#[test]
fn a_click_on_a_tab_opens_it_and_close_closes_the_window() {
    let w = ConquestWindow::default();
    assert_eq!(w.on_control(TAB_ZONES), Some(Click::Tab(Tab::Zones)));
    assert_eq!(w.on_control(TAB_JOIN), Some(Click::Tab(Tab::Join)));
    assert_eq!(w.on_control(TAB_STATS), Some(Click::Tab(Tab::Stats)));
    assert_eq!(w.on_control(CLOSE), Some(Click::Close));
    assert_eq!(w.on_control(TITLE), None);
}

#[test]
fn the_real_template_has_the_controls_the_model_names() {
    use retro_game::resources::Resources;
    use retro_game::template::{self, Fills};
    let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
    let pack = std::path::PathBuf::from(pack);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return;
    }
    let mut rec = Resources::open(&pack, "pt").unwrap();
    let placed = template::measure(&mut rec, MOLD, (0.0, 0.0), &Fills::default()).expect("the template measures");
    assert!(placed.len() >= 10, "{} components", placed.len());
    for name in [TAB_STATS, TAB_ZONES, TAB_JOIN, CLOSE, TITLE, ALIGNMENT_ICON] {
        assert!(template::resolve(&mut rec, MOLD, name).is_some(), "{name} is in {MOLD}");
    }
}
