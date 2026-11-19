//! Path, sight and zones on synthetic maps (C11, C12). The real cases live in `real_server.rs`.

use retro_data::map::{Cell, CellFields};
use retro_game::grid::Grid;
use retro_game::pathfinding::*;
use retro_game::sight::*;
use retro_protocol::path::MovePath;
use std::collections::HashSet;

/// 15 × 17 map, all walkable except the cells in `blocked` (not walkable and blocking sight).
fn map(blocked: &[i32]) -> Grid {
    let (w, h) = (15u32, 17u32);
    let n = (w * h + (w - 1) * (h - 1)) as i32;
    let cell: Vec<Cell> = (0..n)
        .map(|i| {
            let free = !blocked.contains(&i);
            Cell::build(&CellFields {
                active: true,
                line_of_sight: free,
                movement: if free { 4 } else { 0 },
                height: 7,
                slope: 1,
                ground: 1,
                ..Default::default()
            })
        })
        .collect();
    Grid::from_cells(w, h, &cell)
}

#[test]
fn geometry() {
    let g = map(&[]);
    assert_eq!(g.count(), 479);
    // the first row and the first cell of each row are edge
    assert!(g.on_edge(0) && g.on_edge(7) && g.on_edge(14));
    assert!(!g.on_edge(15 + 14 + 3));
    // neighbors and opposite directions
    let c = 200;
    for d in 0..8u8 {
        let v = g.neighbor(c, d, false);
        assert!(v > 0, "direction {d}");
        assert_eq!(g.neighbor(v, (d + 4) % 8, false), c);
    }
    assert_eq!(g.neighbor(c, 0, true), -1, "in a fight, direction 0 is not valid");
    // steps on screen diagonals count 1; on straight lines, 2
    assert_eq!(g.distance(c, g.neighbor(c, 1, false)), 1);
    assert_eq!(g.distance(c, g.neighbor(c, 0, false)), 2);
    assert_eq!(g.distance(c, g.neighbor(c, 2, false)), 2);
    // the center of each cell falls inside its own diamond
    for i in [16, 100, 200, 300, 460] {
        let (x, y) = g.center(i);
        assert_eq!(g.cell_at_point(x, y + 3.0), Some(i));
    }
}

#[test]
fn free_and_checked_path() {
    let g = map(&[]);
    let o = PathOptions::default();
    let cell = find_path(&g, 100, 380, &o).expect("there is a path");
    let path = compress(&g, 100, &cell, false).unwrap();
    assert_eq!(expand(&g, 100, &path, false).unwrap(), cell);
    assert_eq!(MovePath::read(&path.to_string()).unwrap(), path);
    assert!(matches!(check(&g, 100, &path, &HashSet::new()), PathCheck::Accepted { steps, .. } if steps == cell.len()));
    // straight line: a single step
    let straight = find_path(&g, 200, g.neighbor(g.neighbor(200, 1, false), 1, false), &o).unwrap();
    assert_eq!(compress(&g, 200, &straight, false).unwrap().0.len(), 1);
    assert_eq!(find_path(&g, 200, 200, &o), Some(vec![]));
}

#[test]
fn avoids_obstacle_and_fails_when_enclosed() {
    let middle = 200;
    let wall: Vec<i32> = (0..8u8).map(|d| map(&[]).neighbor(middle, d, false)).collect();
    let g = map(&wall);
    let o = PathOptions::default();
    assert_eq!(find_path(&g, middle, 380, &o), None, "cercado");
    let outside = map(&wall[..7]);
    let cell = find_path(&outside, middle, 380, &o).expect("through the gap");
    assert!(cell.iter().all(|c| outside.walkable(*c, false)));
    assert_eq!(cell[0], wall[7]);
    // in a fight only four directions: being surrounded by the four diagonals is enough
    let diag: Vec<i32> = [1u8, 3, 5, 7].iter().map(|&d| map(&[]).neighbor(middle, d, true)).collect();
    let g = map(&diag);
    assert_eq!(find_path(&g, middle, 380, &PathOptions { in_fight: true, ..Default::default() }), None);
    assert!(find_path(&g, middle, 380, &o).is_some());
    // step limit
    let lim = PathOptions { max_steps: Some(2), ..Default::default() };
    assert_eq!(find_path(&map(&[]), 100, 380, &lim), None);
}

#[test]
fn check_like_server() {
    let g0 = map(&[]);
    let b = g0.neighbor(g0.neighbor(200, 1, false), 1, false); // two cells in direction 1
    let middle = g0.neighbor(200, 1, false);
    let path =
        MovePath::read(&format!("b{}", retro_protocol::path::encode_cell(retro_protocol::ids::CellId(b as u16))))
            .unwrap();
    // middle cell not walkable: stops on the start one, with one step counted
    let g = map(&[middle]);
    assert!(matches!(check(&g, 200, &path, &HashSet::new()), PathCheck::Stopped { steps: 1, cell: 200, .. }));
    // middle cell with an end action: stops on it
    let stopped: HashSet<i32> = [middle].into();
    assert!(matches!(check(&g0, 200, &path, &stopped), PathCheck::Stopped { steps: 1, cell, .. } if cell == middle));
    // destination not walkable: refused
    assert_eq!(check(&map(&[b]), 200, &path, &HashSet::new()), PathCheck::Refused);
    // segment that does not reach its cell straight
    let crooked =
        MovePath::read(&format!("a{}", retro_protocol::path::encode_cell(retro_protocol::ids::CellId(b as u16))))
            .unwrap();
    assert_eq!(check(&g0, 200, &crooked, &HashSet::new()), PathCheck::Invalid);
}

#[test]
fn sight_and_zones() {
    let g = map(&[]);
    let a = 200;
    let b = g.neighbor(g.neighbor(g.neighbor(a, 1, true), 1, true), 1, true);
    assert!(line_of_sight(&g, a, b));
    let middle = middle_cells(&g, a, b);
    assert!(!middle.is_empty() && !middle.contains(&a) && !middle.contains(&b));
    let blocked = map(&[middle[0]]);
    assert!(!line_of_sight(&blocked, a, b));
    assert!(line_of_sight(&g, a, g.neighbor(a, 1, true)), "neighbors always see each other");

    let c1 = zone(&g, a, a, ZoneShape::Circle, 1);
    assert_eq!(c1.len(), 5);
    let c2 = zone(&g, a, a, ZoneShape::Circle, 2);
    assert_eq!(c2.len(), 13);
    assert!(c2.iter().all(|&c| g.distance(a, c) <= 2));
    assert_eq!(zone(&g, a, a, ZoneShape::Cross, 2).len(), 9);
    let origin = g.neighbor(a, 5, true);
    let line = zone(&g, a, origin, ZoneShape::Line, 2);
    assert_eq!(line, vec![a, g.neighbor(a, 1, true), g.neighbor(g.neighbor(a, 1, true), 1, true)]);
    assert_eq!(zone(&g, a, a, ZoneShape::TargetOnly('P'), 3), vec![a]);
    assert_eq!(read_zone("Cb", 0), Some((ZoneShape::Circle, 1)));
}
