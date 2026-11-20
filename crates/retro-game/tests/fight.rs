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
