//! C23: the logical scene is built without the data pack and without pixels; the 2D translation follows it.

use retro_game::grid::Grid;
use retro_game::logical::{ActorPlace, CellRole, LogicalScene};
use retro_game::render2d::screen_point;
use retro_game::state::{CurrentMap, GameState, Output};
use retro_game::synthetic;
use retro_protocol::ids::*;
use retro_protocol::map::{Actor, ActorChange};
use retro_protocol::path::{encode_cell, MovePath};
use retro_protocol::{ClientMessage as C, ServerMessage as S};
use std::collections::BTreeMap;

/// Game state on synthetic map 1001 with the player and an NPC, without opening any pack.
fn state() -> (GameState, i32) {
    let m = synthetic::maps().remove(0);
    let grid = Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    let mut e = GameState::new(11);
    e.map = Some(CurrentMap { id: m.plain.id, plain: m.plain, grid });
    e.me = Some(5);
    let me = Actor::character(
        5,
        "Eu",
        1,
        0,
        CellId(m.input as u16),
        1,
        SpriteId(synthetic::AVATAR_SPRITE),
        [Color(Some(0x112233)), Color::NONE, Color::NONE],
        &[Some(synthetic::HAT_ITEM)],
    );
    let npc = Actor::npc(-1, 1, CellId(m.input as u16 - 2), 3, SpriteId(synthetic::NPC_SPRITE));
    e.apply(&S::MapActors(vec![ActorChange::Enter(me), ActorChange::Enter(npc)]));
    (e, m.input)
}

/// Clicks a cell and lets the server confirm the movement (action 4).
fn walk(e: &mut GameState, from: i32, to: i32) {
    let out = e.click_cell(to);
    let [Output::Send(C::RequestMove(path))] = &out[..] else { panic!("{out:?}") };
    let text = format!("a{}{}", encode_cell(CellId(from as u16)), path);
    e.apply(&S::Movement { action: 4, actor: 5, path: MovePath::read(&text).unwrap() });
}

#[test]
fn logical_scene_without_pack() {
    let empty = GameState::new(1).logical_scene();
    assert_eq!(empty, LogicalScene::default());

    let (mut e, start) = state();
    let s = e.logical_scene();
    let map = s.map.expect("map");
    assert_eq!((map.id, map.seed), (1001, 11));
    assert_eq!(s.actors.iter().map(|a| a.id).collect::<Vec<_>>(), vec![-1, 5], "id order");
    let me = s.actor(5).unwrap();
    assert_eq!(me.place, ActorPlace::On(start));
    assert_eq!((me.sprite, me.action.as_str(), me.direction), (synthetic::AVATAR_SPRITE, "static", 1));
    assert_eq!(me.accessories.first(), Some(&Some(synthetic::HAT_ITEM)));
    assert!(me.shows_name() && !s.actor(-1).unwrap().shows_name());

    // walking: between two neighbor cells, progress grows, then on the target
    let target = start + 4;
    walk(&mut e, start, target);
    assert_eq!(e.logical_scene().cells_with(CellRole::Path), e.shown_path);
    let grid = e.map.as_ref().unwrap().grid.clone();
    let mut last = None;
    let mut seen_between = 0;
    for t in (0..3000).step_by(20) {
        e.now_ms = t;
        let s = e.logical_scene();
        let me = s.actor(5).unwrap();
        match me.place {
            ActorPlace::Between { from, to, progress } => {
                seen_between += 1;
                assert!((0.0..=1.0).contains(&progress));
                assert!(grid.direction_to_neighbor(from, to, false).is_some(), "{from} -> {to} are neighbors");
                assert!(me.action == "walk" || me.action == "run");
                if let Some((lf, lp)) = last {
                    assert!(from != lf || progress >= lp, "progress only grows on a segment");
                }
                last = Some((from, progress));
            }
            ActorPlace::On(c) => {
                assert!(c == target || seen_between == 0);
            }
        }
    }
    assert!(seen_between > 3, "the movement is seen between cells");
    // the movement ends on the target (the end is reported by the clock with the pack; here only the place matters)
    assert_eq!(e.logical_scene().actor(5).unwrap().place, ActorPlace::On(target));
}

#[test]
fn logical_scene_is_deterministic_and_enough_for_another_shell() {
    let (mut a, start) = state();
    let (mut b, _) = state();
    walk(&mut a, start, start + 4);
    walk(&mut b, start, start + 4);
    a.now_ms = 333;
    b.now_ms = 333;
    assert_eq!(a.logical_scene(), b.logical_scene());

    // a shell that is not 2D only needs cells: actors per cell, with no sheet, page or crop
    let s = a.logical_scene();
    let mut per_cell: BTreeMap<i32, Vec<i64>> = BTreeMap::new();
    for x in &s.actors {
        per_cell.entry(x.place.nearest_cell()).or_default().push(x.id);
    }
    assert_eq!(per_cell.values().map(Vec::len).sum::<usize>(), 2);
    assert_eq!(per_cell.get(&(start - 2)), Some(&vec![-1]));
}

#[test]
fn screen_point_follows_the_logical_place() {
    let (e, start) = state();
    let grid = &e.map.as_ref().unwrap().grid;
    let to = grid.neighbor(start, 1, false);
    assert_eq!(screen_point(grid, &ActorPlace::On(start)), grid.center(start));
    let (ax, ay) = grid.center(start);
    let (bx, by) = grid.center(to);
    let half = screen_point(grid, &ActorPlace::Between { from: start, to, progress: 0.5 });
    assert_eq!(half, (ax + (bx - ax) * 0.5, ay + (by - ay) * 0.5));
    assert_eq!(ActorPlace::Between { from: start, to, progress: 0.49 }.nearest_cell(), start);
    assert_eq!(ActorPlace::Between { from: start, to, progress: 0.5 }.nearest_cell(), to);
}

/// A monster group as the game server writes it (`GM` item, id -1000, kind -3): one actor on its cell, with its
/// figure and direction, in the logical scene of the map. Ids and figures here are synthetic.
#[test]
fn monster_group_from_the_server_line_is_an_actor_on_its_cell() {
    let (mut e, _) = state();
    let cell = 47;
    let line = format!("+{cell};3;0;-1000;9001;-3;7001^100;2;-1,-1,-1;0,0,0,0;");
    e.apply(&S::MapActors(vec![ActorChange::read(&line)]));
    let s = e.logical_scene();
    let g = s.actor(-1000).expect("the group is an actor of the map");
    assert_eq!(g.kind, Some(retro_protocol::map::ActorKind::MonsterGroup));
    assert_eq!((g.place, g.sprite, g.direction), (ActorPlace::On(cell), 7001, 3));
}

/// `GDC`: a door cell opens (movement field of the mask) and closes again (mask zero), and the walk follows it.
#[test]
fn a_cell_change_opens_and_closes_a_door_for_the_walk() {
    let (mut e, _) = state();
    let door = 40i32;
    let walkable = |e: &GameState| e.map.as_ref().unwrap().grid.walkable(door, false);
    let mut raw = e.map.as_ref().unwrap().plain.cells[door as usize];
    // the door is shut: no movement on its cell
    raw.raw[2] &= 7;
    e.map.as_mut().unwrap().plain.cells[door as usize] = raw;
    e.map.as_mut().unwrap().grid.cells[door as usize].movement = 0;
    assert!(!walkable(&e));
    let mut open = raw;
    open.raw[2] = (raw.raw[2] & 7) | (4 << 3);
    e.apply(&S::CellChange { cell: CellId(door as u16), data: format!("{}800", open.text()), permanent: true });
    assert!(walkable(&e));
    assert_eq!(e.map.as_ref().unwrap().plain.cells[door as usize].fields().movement, 4);
    e.apply(&S::CellChange { cell: CellId(door as u16), data: format!("{}0", raw.text()), permanent: true });
    assert!(!walkable(&e));
    // a change that does not carry the movement field leaves the cell alone
    e.apply(&S::CellChange { cell: CellId(door as u16), data: format!("{}1", open.text()), permanent: false });
    assert!(!walkable(&e));
}
