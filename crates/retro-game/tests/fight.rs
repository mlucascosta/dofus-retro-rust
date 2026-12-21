//! C19: the fight state on the client and the checks before sending (synthetic map, no pack).

use retro_data::typed_lang::SpellLevel;
use retro_game::fight::{FightPhase, FightRefusal, FightState};
use retro_game::grid::Grid;
use retro_game::synthetic;
use retro_protocol::fight::{FightAction, FightJoin, FightPlaces, FighterTurnState};
use retro_protocol::ids::CellId;
use retro_protocol::{ClientMessage as C, ServerMessage as S};

fn grid() -> (Grid, i32) {
    let m = synthetic::maps().remove(1);
    (Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells), m.input)
}

fn level(ap: i64, min: i64, max: i64, line_only: bool, sight: bool, free: bool) -> SpellLevel {
    SpellLevel {
        level: 1,
        effects: vec![],
        critical_effects: vec![],
        ap_cost: ap,
        range_min: min,
        range_max: max,
        critical_hit: 0,
        critical_failure: 0,
        line_only,
        line_of_sight: sight,
        free_cell: free,
        boostable_range: false,
        undeciphered_11: 0,
        casts_per_turn: 0,
        casts_per_target: 0,
        cooldown: 0,
        zones: "Pa".into(),
        required_states: vec![],
        forbidden_states: vec![],
        required_level: 1,
        failure_ends_turn: false,
        id: 1,
    }
}

fn alive(id: i64, cell: i32, ap: i64, mp: i64) -> FighterTurnState {
    FighterTurnState::Alive { id, life: 50, ap, mp, cell: Some(CellId(cell as u16)), max_life: 50 }
}

/// Fight with me (5) and a monster (-9) placed `gap` diagonal steps away (direction 1).
fn fight(gap: usize) -> (FightState, Grid, i32, i32) {
    let (g, start) = grid();
    let mut other = start;
    for _ in 0..gap {
        other = g.neighbor(other, 1, true);
    }
    let join = FightJoin { state: 2, cancel_button: true, duel: false, spectator: false, time_ms: 0, kind: 4 };
    let mut f = FightState::new(join, 5);
    let near = g.neighbor(start, 3, true);
    let places = FightPlaces {
        teams: [vec![CellId(start as u16), CellId(near as u16)], vec![CellId(other as u16)]],
        my_team: 0,
    };
    f.apply(&S::FightPlaces(places), 0);
    f.apply(&S::FightCells(vec![(5, CellId(start as u16)), (-9, CellId(other as u16))]), 0);
    (f, g, start, other)
}

#[test]
fn placement_and_turns() {
    let (mut f, g, start, other) = fight(3);
    assert_eq!(f.phase, FightPhase::Placement);
    assert_eq!(f.fighters[&5].team, Some(0));
    assert_eq!(f.fighters[&-9].team, Some(1));
    let near = g.neighbor(start, 3, true);
    assert_eq!(f.place(near), Ok(C::Place(CellId(near as u16))));
    assert_eq!(f.place(other), Err(FightRefusal::NotAPlacementCell));
    assert_eq!(f.ready(true), Ok(C::Ready(true)));
    assert_eq!(f.pass(), Err(FightRefusal::NotMyTurn));

    f.apply(&S::FightStarted, 0);
    f.apply(&S::TurnOrder(vec![5, -9]), 0);
    f.apply(&S::FighterStates(vec![alive(5, start, 6, 3), alive(-9, other, 4, 2)]), 0);
    f.apply(&S::TurnStarted { id: 5, time_ms: 30000 }, 1000);
    assert!(f.my_turn());
    assert_eq!(f.turn_ends_ms, Some(31000));
    assert_eq!(f.place(near), Err(FightRefusal::NotPlacement));
    assert_eq!(f.pass(), Ok(C::PassTurn));

    // the server's fight actions change life, AP and MP
    for a in [FightAction::Ap { target: 5, delta: -3 }, FightAction::Life { source: 5, target: -9, delta: -60 }] {
        let (kind, fields) = a.write();
        assert!(f.apply(&S::GameAction { action: None, kind, fields }, 1000));
    }
    assert_eq!(f.fighters[&5].ap, 3);
    assert!(f.fighters[&-9].dead && f.fighters[&-9].life == 0);
    f.apply(&S::TurnFinished(5), 2000);
    assert!(!f.my_turn());
    f.apply(&S::FightEnded { duration_ms: Some(9), raw: "9|5|0".into() }, 2000);
    assert_eq!((f.phase, f.duration_ms), (FightPhase::Ended, Some(9)));
}

#[test]
fn the_end_keeps_my_experience_and_kamas_from_the_server_text() {
    let join = FightJoin { state: 2, cancel_button: true, duel: false, spectator: false, time_ms: 0, kind: 4 };
    let mut f = FightState::new(join.clone(), 5);
    f.apply(&S::FightEnded { duration_ms: Some(9), raw: "9|5|0|2;5;Bow;5;21;0;40;55;100;25;;;;12|".into() }, 2000);
    let mine = f.end.as_ref().and_then(|e| e.entries.iter().find(|x| x.id == 5)).expect("my line");
    assert_eq!((mine.xp_won, mine.xp, mine.xp_min, mine.xp_max, mine.kamas_won), (25, 55, 40, 100, 12));
    assert_eq!(retro_game::texts::fight_kamas_won(12), "Kamas +12");
    assert_eq!(retro_game::texts::fight_xp_won(25, 55, 40, 100), "XP +25  (nível: 40 / 55 / 100)");
    // a text that does not read keeps the end without the lines
    let mut g2 = FightState::new(join, 5);
    g2.apply(&S::FightEnded { duration_ms: Some(9), raw: "x|5|0".into() }, 2000);
    assert!(g2.end.is_none() && g2.phase == FightPhase::Ended);
}

#[test]
fn the_end_reads_the_items_won() {
    assert_eq!(retro_protocol::fight::read_items("3~2,4~1"), vec![(3, 2), (4, 1)]);
    assert!(retro_protocol::fight::read_items("").is_empty());
    assert!(retro_protocol::fight::read_items("x~1,5").is_empty());
    assert_eq!(retro_game::texts::fight_items_won(&["Pao x2".to_owned()]), "Objetos ganhos: Pao x2");
}

#[test]
fn walking_uses_the_mp_and_avoids_fighters() {
    let (mut f, g, start, other) = fight(2);
    f.apply(&S::FightStarted, 0);
    f.apply(&S::FighterStates(vec![alive(5, start, 6, 2), alive(-9, other, 4, 2)]), 0);
    f.apply(&S::TurnStarted { id: 5, time_ms: 30000 }, 0);
    let reach = f.reachable(&g);
    assert!(!reach.is_empty());
    assert!(!reach.contains(&other), "the monster's cell is taken");
    assert!(reach.iter().all(|&c| g.distance(start, c) <= 2));
    let far = (0..g.count() as i32).find(|&c| g.walkable(c, true) && g.distance(start, c) == 5).unwrap();
    assert_eq!(f.move_to(&g, far), Err(FightRefusal::NoPath), "3 cells away needs more than 2 MP");
    let one = g.neighbor(start, 5, true);
    assert!(matches!(f.move_to(&g, one), Ok(C::RequestMove(_))));
}

#[test]
fn casting_checks() {
    let (mut f, g, start, other) = fight(3);
    f.apply(&S::FightStarted, 0);
    f.apply(&S::FighterStates(vec![alive(5, start, 4, 3), alive(-9, other, 4, 2)]), 0);
    let l = level(3, 1, 6, false, true, false);
    assert_eq!(f.check_cast(&g, &l, other), Err(FightRefusal::NotMyTurn));
    f.apply(&S::TurnStarted { id: 5, time_ms: 30000 }, 0);
    assert_eq!(f.check_cast(&g, &l, other), Ok(()));
    assert_eq!(f.cast(&g, 7, &l, other), Ok(C::CastSpell { spell: 7, cell: CellId(other as u16) }));
    assert_eq!(f.check_cast(&g, &level(5, 1, 6, false, true, false), other), Err(FightRefusal::NotEnoughAp));
    assert_eq!(f.check_cast(&g, &level(3, 1, 2, false, true, false), other), Err(FightRefusal::OutOfRange));
    assert_eq!(f.check_cast(&g, &level(3, 1, 6, false, true, true), other), Err(FightRefusal::CellNotFree));
    // a cell off the fight lines through my cell
    let off = g.neighbor(g.neighbor(start, 1, true), 3, true);
    assert!(g.x(off) != g.x(start) && g.y(off) != g.y(start));
    assert_eq!(f.check_cast(&g, &level(3, 1, 6, true, false, false), off), Err(FightRefusal::NotInLine));
    // a fighter in between blocks the line of sight
    let behind = g.neighbor(other, 1, true);
    assert_eq!(f.check_cast(&g, &l, behind), Err(FightRefusal::NoLineOfSight));
    assert!(f.check_cast(&g, &level(3, 1, 6, false, false, false), behind).is_ok(), "no sight needed");
    let castable = f.castable(&g, &l);
    assert!(castable.contains(&other) && !castable.contains(&behind));
}

#[test]
fn the_timeline_lines_up_portraits_frames_the_current_one_and_shows_life() {
    use retro_game::scene::{Drawing, Scene};
    use retro_game::state::GameState;
    use retro_game::windows::{timeline, timeline_place, TEAM_COLORS, TIMELINE_LIFE, TIMELINE_STEP};
    let pack = std::env::temp_dir().join(format!("retro-timeline-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let mut rec = retro_game::resources::Resources::open(&pack, "pt").unwrap();
    let (mut f, ..) = fight(3);
    f.apply(&S::TurnOrder(vec![-9, 5]), 0);
    f.apply(
        &S::FighterStates(vec![
            alive(5, 0, 6, 3),
            FighterTurnState::Alive { id: -9, life: 25, ap: 6, mp: 3, cell: None, max_life: 100 },
        ]),
        0,
    );
    f.current = Some(5);
    let mut game = GameState::new(1);

    // the row ends at the timeline component, one step per portrait, in turn order
    assert_eq!(timeline_place(1, 2), (727.0 - TIMELINE_STEP, 390.0));
    assert_eq!(timeline_place(0, 2), (727.0 - 2.0 * TIMELINE_STEP, 390.0));
    let mut c = Scene::new(742, 556, [0, 0, 0, 255]);
    game.fight = Some(f.clone());
    timeline(&mut c, &mut rec, &game, &f);
    let bars: Vec<(f32, f32, [u8; 4])> = c
        .items()
        .iter()
        .filter_map(|(_, d)| match d {
            Drawing::Rect { x, height, color, .. } if TEAM_COLORS.contains(color) => Some((*x, *height, *color)),
            _ => None,
        })
        .collect();
    // the monster first (team 1, a quarter of its life), then me (team 0, full)
    let (x0, _) = timeline_place(0, 2);
    let (x1, _) = timeline_place(1, 2);
    let full = TIMELINE_LIFE.3;
    assert_eq!(
        bars,
        [(x0 + TIMELINE_LIFE.0, (full * 0.25).round(), TEAM_COLORS[1]), (x1 + TIMELINE_LIFE.0, full, TEAM_COLORS[0])]
    );

    // a dead fighter leaves the row; the other one takes the end of it
    f.apply(&S::FighterStates(vec![alive(5, 0, 6, 3), FighterTurnState::Dead(-9)]), 0);
    let mut c = Scene::new(742, 556, [0, 0, 0, 255]);
    timeline(&mut c, &mut rec, &game, &f);
    let xs: Vec<f32> = c
        .items()
        .iter()
        .filter_map(|(_, d)| match d {
            Drawing::Rect { x, color, .. } if TEAM_COLORS.contains(color) => Some(*x),
            _ => None,
        })
        .collect();
    assert_eq!(xs, [timeline_place(0, 1).0 + TIMELINE_LIFE.0]);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn the_fight_keeps_effects_on_fighters_and_challenges() {
    let (mut f, ..) = fight(3);
    f.apply(&S::read("GIE101;-9;1;;;;1;249").unwrap(), 0);
    assert_eq!(f.effects_on, [(-9, 101, ["1", "", "", "", "1", "249"].map(String::from).to_vec())]);
    f.apply(&S::read("Gd47;0;;106;0;106;0;").unwrap(), 0);
    f.apply(&S::read("Gd47;0;;106;0;106;0;").unwrap(), 0);
    assert_eq!(f.challenges, [(47, None)]);
    f.apply(&S::read("GdOK47").unwrap(), 0);
    f.apply(&S::read("GdKO3").unwrap(), 0);
    assert_eq!(f.challenges, [(47, Some(true)), (3, Some(false))]);
}

#[test]
fn the_challenges_stand_in_a_column_with_their_mark() {
    use retro_game::scene::{Drawing, Scene};
    use retro_game::windows::{challenge_place, challenges, CHALLENGE_GAP, CHALLENGE_SIDE};
    let pack = std::env::temp_dir().join(format!("retro-challenges-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let mut rec = retro_game::resources::Resources::open(&pack, "pt").unwrap();
    let (mut f, ..) = fight(3);
    // no challenge: nothing drawn
    let mut c = Scene::new(742, 556, [0, 0, 0, 255]);
    challenges(&mut c, &mut rec, &f, true);
    assert!(c.items().is_empty());
    // two challenges, the column grows down by the icon and the gap; the synthetic pack has no icon art, so each one is
    // a box at its place
    f.apply(&S::read("Gd1").unwrap(), 0);
    f.apply(&S::read("Gd2").unwrap(), 0);
    assert_eq!(challenge_place(1).1 - challenge_place(0).1, CHALLENGE_SIDE + CHALLENGE_GAP);
    let mut c = Scene::new(742, 556, [0, 0, 0, 255]);
    challenges(&mut c, &mut rec, &f, true);
    let boxes: Vec<(f32, f32)> = c
        .items()
        .iter()
        .filter_map(|(_, d)| match d {
            Drawing::Rect { x, y, width, .. } if *width == CHALLENGE_SIDE => Some((*x, *y)),
            _ => None,
        })
        .collect();
    assert_eq!(boxes, [challenge_place(0), challenge_place(1)]);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn the_challenge_column_opens_and_closes_on_its_button() {
    use retro_game::scene::{Drawing, Scene};
    use retro_game::state::GameState;
    use retro_game::ui::{Event, Screen, Ui};
    use retro_game::windows::{challenges, CHALLENGE_SIDE};
    let pack = std::env::temp_dir().join(format!("retro-challenge-column-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let mut rec = retro_game::resources::Resources::open(&pack, "pt").unwrap();
    let (mut f, ..) = fight(3);
    f.apply(&S::read("Gd1").unwrap(), 0);
    let icons = |c: &Scene| {
        c.items().iter().filter(|(_, d)| matches!(d, Drawing::Rect { width, .. } if *width == CHALLENGE_SIDE)).count()
    };
    // closed: no icon is drawn; open: one icon (the first challenge, undecided)
    let mut c = Scene::new(742, 556, [0, 0, 0, 255]);
    challenges(&mut c, &mut rec, &f, false);
    assert_eq!(icons(&c), 0);
    let mut c = Scene::new(742, 556, [0, 0, 0, 255]);
    challenges(&mut c, &mut rec, &f, true);
    assert_eq!(icons(&c), 1);

    // the synthetic pack has no template, so the box of the button is set by hand on the ui
    // the button of the ui flips the column: a click on it closes, a click again opens, a click off it does nothing
    let button = (9.5, 49.0, 40.0, 40.0);
    let mut ui = Ui::new(None);
    ui.screen = Screen::Game;
    *ui.challenge_button.borrow_mut() = Some(button);
    let mut game = GameState::new(1);
    game.fight = Some(f.clone());
    let on_button = (button.0 + 5.0, button.1 + 5.0);
    ui.event(Event::Click { x: on_button.0, y: on_button.1 }, &mut game);
    assert!(ui.challenges_closed);
    ui.event(Event::Click { x: 300.0, y: 300.0 }, &mut game);
    assert!(ui.challenges_closed);
    ui.event(Event::Click { x: on_button.0, y: on_button.1 }, &mut game);
    assert!(!ui.challenges_closed);

    // (the card of a challenge under the pointer is left out while closed: that is in ui.rs, checked by the shot)
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn effect_texts_take_their_values() {
    use retro_game::texts::{effect_text, fighter_effect};
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(effect_text("AP lost by the target: #1{~1~2 }#2", 101, &v(&["1", ""])), "AP lost by the target: 1");
    assert_eq!(effect_text("+#1{~1~2 a }#2 PA", 111, &v(&["1", "3"])), "+1 a 3 PA");
    assert_eq!(effect_text("Estado #3", 950, &v(&["8", "", "8"])), "Estado 8");
    assert_eq!(effect_text("", 999, &v(&[])), "Efeito 999");
    assert_eq!(fighter_effect("PV restaurados 5", Some(2)), "PV restaurados 5 (2 turnos)");
    assert_eq!(fighter_effect("x", Some(1)), "x (1 turno)");
    assert_eq!(fighter_effect("x", None), "x");
}

#[test]
fn the_card_of_the_fighter_under_the_pointer() {
    use retro_game::scene::{Drawing, Scene};
    use retro_game::state::GameState;
    use retro_game::windows::{fighter_card, timeline_place};
    let pack = std::env::temp_dir().join(format!("retro-card-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let mut rec = retro_game::resources::Resources::open(&pack, "pt").unwrap();
    let (mut f, ..) = fight(3);
    f.apply(&S::TurnOrder(vec![5, -9]), 0);
    f.apply(&S::FighterStates(vec![alive(5, 0, 6, 3), alive(-9, 0, 4, 2)]), 0);
    f.apply(&S::read("GIE108;-9;5;;;;2;0").unwrap(), 0);
    let game = GameState::new(1);
    let texts_at = |p: (f32, f32), rec: &mut retro_game::resources::Resources| {
        let mut c = Scene::new(742, 556, [0, 0, 0, 255]);
        fighter_card(&mut c, rec, &game, &f, p);
        c.items()
            .iter()
            .filter_map(|(_, d)| if let Drawing::Text { text, .. } = d { Some(text.clone()) } else { None })
            .collect::<Vec<_>>()
    };
    // over the portrait of the monster (second in the order): its card, with its effect
    let (x, y) = timeline_place(1, 2);
    let lines = texts_at((x + 10.0, y + 10.0), &mut rec);
    assert_eq!(lines[0], "-9");
    assert_eq!(lines[1], "Vida 50 / 50");
    assert!(lines.iter().any(|l| l.ends_with("(2 turnos)")), "{lines:?}");
    // over nothing: no card
    assert!(texts_at((300.0, 5.0), &mut rec).is_empty());
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn the_card_of_the_challenge_under_the_pointer() {
    use retro_game::scene::{Drawing, Scene};
    use retro_game::windows::{challenge_card, challenge_place};
    let pack = std::env::temp_dir().join(format!("retro-challenge-card-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let rec = retro_game::resources::Resources::open(&pack, "pt").unwrap();
    let (mut f, ..) = fight(3);
    f.apply(&S::read("Gd1").unwrap(), 0);
    let card_at = |p: (f32, f32), f: &retro_game::fight::FightState, rec: &retro_game::resources::Resources| {
        let mut c = Scene::new(742, 556, [0, 0, 0, 255]);
        let drawn = challenge_card(&mut c, rec, f, p);
        let lines: Vec<String> = c
            .items()
            .iter()
            .filter_map(|(_, d)| if let Drawing::Text { text, .. } = d { Some(text.clone()) } else { None })
            .collect();
        (drawn, lines)
    };
    // over the icon of the challenge: its name, the start of what it asks, and no state while undecided
    let (x, y) = challenge_place(0);
    let (drawn, lines) = card_at((x + 5.0, y + 5.0), &f, &rec);
    assert!(drawn);
    assert_eq!(lines[0], "Sem fugir");
    assert!(lines[1].starts_with("Vença"), "{lines:?}");
    assert!(!lines.iter().any(|l| l.starts_with("Desafio")), "{lines:?}");
    // decided: the state line at the end
    f.apply(&S::read("GdOK1").unwrap(), 0);
    let (_, lines) = card_at((x + 5.0, y + 5.0), &f, &rec);
    assert_eq!(lines.last().map(String::as_str), Some("Desafio cumprido"));
    // away from the icons: no card
    let (drawn, lines) = card_at((300.0, 300.0), &f, &rec);
    assert!(!drawn && lines.is_empty());
    let _ = std::fs::remove_dir_all(&pack);
}

/// The limits of a spell, as the original client greys it out: casts per turn, casts on one target in the turn,
/// and turns to wait. A level-200 fighter cast a spell over and over that the server kept refusing.
#[test]
fn spell_limits_per_turn_per_target_and_cooldown() {
    let (mut f, g, start, other) = fight(3);
    f.apply(&S::FightStarted, 0);
    f.apply(&S::FighterStates(vec![alive(5, start, 12, 3), alive(-9, other, 4, 2)]), 0);
    f.apply(&S::TurnStarted { id: 5, time_ms: 30000 }, 0);
    let cast = |f: &mut FightState, cell: i32| {
        f.apply(&S::read(&format!("GA;300;5;7,{cell},806,1,21,2,1")).unwrap(), 0);
    };
    let mut l = level(3, 1, 6, false, false, false);
    l.casts_per_turn = 2;
    l.casts_per_target = 1;
    assert_eq!(f.check_limits(7, &l, other), Ok(()));
    cast(&mut f, other);
    assert_eq!(f.check_limits(7, &l, other), Err(FightRefusal::TooManyOnTarget));
    assert_eq!(f.cast(&g, 7, &l, other), Err(FightRefusal::TooManyOnTarget));
    let elsewhere = g.neighbor(other, 1, true);
    assert_eq!(f.check_limits(7, &l, elsewhere), Ok(()));
    cast(&mut f, elsewhere);
    assert_eq!(f.check_limits(7, &l, start), Err(FightRefusal::TooManyCasts));
    // a new turn of mine clears the turn counts; a cooldown of 2 still waits one more turn
    l.cooldown = 2;
    f.apply(&S::TurnFinished(5), 0);
    f.apply(&S::TurnStarted { id: 5, time_ms: 30000 }, 0);
    assert_eq!(f.check_limits(7, &l, other), Err(FightRefusal::Cooldown));
    f.apply(&S::TurnFinished(5), 0);
    f.apply(&S::TurnStarted { id: 5, time_ms: 30000 }, 0);
    assert_eq!(f.check_limits(7, &l, other), Ok(()));
    // the monster's casts do not count for me
    f.apply(&S::read(&format!("GA;300;-9;7,{other},806,1,21,2,1")).unwrap(), 0);
    assert_eq!(f.turn_casts.len(), 0);
}

#[test]
fn the_panel_model_follows_the_server_messages() {
    use retro_game::fight_panel::FightPanel;
    let (mut f, g, start, other) = fight(3);
    let near = g.neighbor(start, 3, true);
    // placement: my team's cells, mine included, not ready yet
    let p = FightPanel::build(&f, Some(&g), None, 0);
    assert_eq!(p.phase, FightPhase::Placement);
    assert_eq!(p.placement_cells, vec![start, near]);
    assert!(!p.ready && p.end.is_none() && p.range_cells.is_empty());
    f.apply(&S::FighterReady { ready: true, id: 5 }, 0);
    assert!(FightPanel::build(&f, Some(&g), None, 0).ready);

    // turn: whose turn, AP/MP, seconds left, timeline
    f.apply(&S::FightStarted, 0);
    f.apply(&S::TurnOrder(vec![5, -9]), 0);
    f.apply(&S::FighterStates(vec![alive(5, start, 6, 3), alive(-9, other, 4, 2)]), 0);
    f.apply(&S::TurnStarted { id: 5, time_ms: 30000 }, 1000);
    let p = FightPanel::build(&f, Some(&g), None, 11_000);
    assert!(p.my_turn && p.placement_cells.is_empty());
    assert_eq!((p.current, p.ap, p.mp, p.seconds_left), (Some(5), 6, 3, Some(20)));
    assert_eq!(p.timeline.iter().map(|t| (t.id, t.current)).collect::<Vec<_>>(), vec![(5, true), (-9, false)]);

    // spell range: only while a spell is chosen
    let lv = level(3, 1, 2, false, false, false);
    assert!(FightPanel::build(&f, Some(&g), Some(&lv), 0).range_cells.is_empty());
    f.selected_spell = Some(1);
    let p = FightPanel::build(&f, Some(&g), Some(&lv), 0);
    assert_eq!(p.selected_spell, Some(1));
    assert_eq!(p.range_cells, f.castable(&g, &lv));
    assert!(!p.range_cells.is_empty() && !p.range_cells.contains(&start));
    // out of AP: nothing to cast
    f.apply(&S::FighterStates(vec![alive(5, start, 2, 3)]), 0);
    assert!(FightPanel::build(&f, Some(&g), Some(&lv), 0).range_cells.is_empty());

    // end: winners, losers, XP, kamas and drops
    f.apply(
        &S::FightEnded {
            duration_ms: Some(9),
            raw: "9|5|0|2;5;Bow;5;21;0;40;55;100;25;;;3~2,4~1;12|2;6;Ana;7;21;1;;;;;;;;|".into(),
        },
        2000,
    );
    let p = FightPanel::build(&f, Some(&g), None, 2000);
    let end = p.end.expect("end panel");
    assert!(end.won);
    assert_eq!(end.winners.len(), 1);
    assert_eq!((end.winners[0].xp_won, end.winners[0].kamas_won), (25, 12));
    assert_eq!(end.winners[0].items, vec![(3, 2), (4, 1)]);
    assert_eq!(end.losers.iter().map(|r| r.id).collect::<Vec<_>>(), vec![6]);
    let lines = end.lines(|m| format!("item{m}"));
    assert_eq!(lines[0], "Vitória!");
    assert!(lines.contains(&"Objetos ganhos: item3 x2, item4 x1".to_owned()));
    assert!(lines.contains(&"Derrotados".to_owned()));
}

#[test]
fn the_scene_highlights_placement_reach_and_range_with_roles() {
    use retro_game::logical::CellRole;
    use retro_game::state::{CurrentMap, GameState};
    let (mut f, g, start, other) = fight(3);
    let near = g.neighbor(start, 3, true);
    let m = synthetic::maps().remove(1);
    let mut e = GameState::new(1);
    e.map = Some(CurrentMap { id: m.plain.id, plain: m.plain, grid: g.clone() });

    // placement: my free cells and the other team's cells, each with its own role
    let enemy = f.places[1].clone();
    e.fight = Some(f.clone());
    let s = e.logical_scene();
    assert_eq!(s.cells_with(CellRole::PlacementMine), vec![start, near]);
    assert_eq!(s.cells_with(CellRole::PlacementEnemy), enemy);
    assert!(s.cells_with(CellRole::Range).is_empty() && s.cells_with(CellRole::Reachable).is_empty());

    // my turn without a spell: the walkable cells; with a spell: its range, as the panel says
    f.apply(&S::FightStarted, 0);
    f.apply(&S::TurnOrder(vec![5, -9]), 0);
    f.apply(&S::FighterStates(vec![alive(5, start, 6, 3), alive(-9, other, 4, 2)]), 0);
    f.apply(&S::TurnStarted { id: 5, time_ms: 30000 }, 1000);
    e.fight = Some(f.clone());
    let s = e.logical_scene();
    assert_eq!(s.cells_with(CellRole::Reachable), f.reachable(&g));
    assert!(s.cells_with(CellRole::PlacementMine).is_empty() && s.cells_with(CellRole::PlacementEnemy).is_empty());
    let lv = level(3, 1, 2, false, false, false);
    f.selected_spell = Some(1);
    e.spell_levels.insert(1, lv.clone());
    e.fight = Some(f.clone());
    let s = e.logical_scene();
    assert_eq!(s.cells_with(CellRole::Range), f.castable(&g, &lv));
    assert!(s.cells_with(CellRole::Reachable).is_empty() && !s.cells_with(CellRole::Range).is_empty());
}

/// A fighter that joins first stands on the cell of its group, which the other side's placement list holds: its team is
/// the one of the cell it places on, not the one the cell it started from suggests (spec 50, T228).
#[test]
fn a_fighter_that_starts_on_a_cell_of_the_other_side_takes_its_team_from_the_cell_it_places_on() {
    let (g, start) = grid();
    let (mine, theirs) = (g.neighbor(start, 3, true), g.neighbor(start, 1, true));
    let join = FightJoin { state: 2, cancel_button: true, duel: false, spectator: false, time_ms: 0, kind: 4 };
    let mut f = FightState::new(join, 5);
    // the leader (1) is seen on `theirs` before the places are known, then the places arrive
    f.apply(&S::FightCells(vec![(1, CellId(theirs as u16))]), 0);
    let places = FightPlaces {
        teams: [vec![CellId(start as u16), CellId(mine as u16)], vec![CellId(theirs as u16)]],
        my_team: 0,
    };
    f.apply(&S::FightPlaces(places), 0);
    // the leader places on a cell of my team
    f.apply(&S::FightCells(vec![(1, CellId(mine as u16))]), 0);
    assert_eq!(f.fighters[&1].team, Some(0), "it stands on a cell of the first side now");
    // once the fight runs the cells no longer say anything: the team stays
    f.apply(&S::FightStarted, 0);
    f.apply(&S::FightCells(vec![(1, CellId(theirs as u16))]), 0);
    assert_eq!(f.fighters[&1].team, Some(0));
}

fn act(f: &mut FightState, a: FightAction) {
    let (kind, fields) = a.write();
    assert!(f.apply(&S::GameAction { action: None, kind, fields }, 0));
}

#[test]
fn a_buff_stays_for_its_turns_and_goes_with_the_turn_of_its_target() {
    let (mut f, ..) = fight(3);
    f.apply(&S::FightStarted, 0);
    act(&mut f, FightAction::Buff { effect: 126, caster: 5, target: 5, value: 40, turns: 2 });
    act(&mut f, FightAction::Buff { effect: 118, caster: 5, target: -9, value: 10, turns: -1 });
    assert_eq!(f.effects_of(5), vec![(126, Some(2))]);
    // a negative number of turns is a buff that does not run out
    assert_eq!(f.effects_of(-9), vec![(118, None)]);
    // the turn of someone else does not age it
    f.apply(&S::TurnFinished(-9), 0);
    assert_eq!(f.effects_of(5), vec![(126, Some(2))]);
    f.apply(&S::TurnFinished(5), 0);
    assert_eq!(f.effects_of(5), vec![(126, Some(1))]);
    f.apply(&S::TurnFinished(5), 0);
    assert!(f.effects_of(5).is_empty());
    assert_eq!(f.effects_of(-9), vec![(118, None)]);
}

#[test]
fn the_unbewitch_and_the_death_take_the_effects_off() {
    let (mut f, ..) = fight(3);
    f.apply(&S::FightStarted, 0);
    act(&mut f, FightAction::Buff { effect: 126, caster: 5, target: 5, value: 40, turns: 4 });
    act(&mut f, FightAction::Buff { effect: 119, caster: 5, target: -9, value: 5, turns: 4 });
    act(&mut f, FightAction::Unbewitch { caster: -9, target: 5 });
    assert!(f.effects_of(5).is_empty());
    assert_eq!(f.effects_of(-9).len(), 1);
    f.apply(&S::FighterStates(vec![alive(-9, 0, 3, 3)]), 0);
    act(&mut f, FightAction::Life { source: 5, target: -9, delta: -60 });
    assert!(f.effects_of(-9).is_empty());
}

#[test]
fn a_summoned_creature_is_marked() {
    let (mut f, ..) = fight(3);
    assert!(!f.fighters[&-9].summoned);
    f.mark_summoned(-9);
    assert!(f.fighters[&-9].summoned && !f.fighters[&5].summoned);
    // an unknown fighter is left alone
    f.mark_summoned(77);
    assert!(!f.fighters.contains_key(&77));
}

#[test]
fn a_fighter_line_settles_the_side_without_placement_cells() {
    // a character that comes back into a fight in progress gets no placement cells: the sides come from the lines of the
    // fighters, and my own side from my own line
    let mut f = FightState::new(
        FightJoin { state: 3, cancel_button: false, duel: false, spectator: false, time_ms: 0, kind: 0 },
        5,
    );
    f.put(5, 100);
    f.put(-9, 200);
    assert_eq!((f.fighters[&5].team, f.fighters[&-9].team), (None, None));
    f.set_team(5, 1);
    f.set_team(-9, 0);
    assert_eq!((f.fighters[&5].team, f.fighters[&-9].team), (Some(1), Some(0)));
    assert_eq!(f.my_team, 1, "my side is the one of my line");
    f.set_team(-77, 1);
    assert!(!f.fighters.contains_key(&-77), "a line for a fighter not put on the map does not make one");
}

/// A summon comes as action 181 with the new fighter as a map line (the creature of a summoner class, line from a real
/// fight): the client puts it on the map, on its cell, so it is drawn and its cell counts as taken.
#[test]
fn a_summoned_creature_enters_the_map_on_its_cell() {
    let mut game = retro_game::state::GameState::new(1);
    let line = "GA;181;1;+206;1;0;-2007;2609;-2;1098^100;1;-1;-1;-1;0,0,0,0;100;6;3;0";
    game.apply(&S::read(line).unwrap());
    assert_eq!(game.actors.get(&-2007).map(|a| a.cell), Some(206));
}
