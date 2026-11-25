//! Line of sight and spell zones (C12), with the reference server behavior. Specification:
//! `ESPECIFICACOES/12-caminho-e-visao.md`.

use crate::grid::{opposite, Grid};

/// Cells that may block the sight between `a` and `b`, in the order the rule visits them (numbers outside the map
/// may come; the caller ignores them).
pub fn middle_cells(grid: &Grid, a: i32, b: i32) -> Vec<i32> {
    let mut list = Vec::new();
    let (mut c1, mut c2) = (a, b);
    let mut dir: u8 = 1;
    let mut turns = 0;
    while grid.distance(c1, c2) > 2 && turns < 300 {
        let dx = grid.x(c1) - grid.x(c2);
        let dy = grid.y(c1) - grid.y(c2);
        match dx.abs().cmp(&dy.abs()) {
            std::cmp::Ordering::Greater => dir = if dx > 0 { 5 } else { 1 },
            std::cmp::Ordering::Less => dir = if dy > 0 { 7 } else { 3 },
            std::cmp::Ordering::Equal => {
                if turns == 0 {
                    return perfect_diagonal(grid, a, b, dx, dy);
                }
                dir = if dir == 5 || dir == 1 {
                    if dy > 0 {
                        7
                    } else {
                        3
                    }
                } else if dx > 0 {
                    5
                } else {
                    1
                };
            }
        }
        c1 = grid.neighbor(c1, dir, true);
        c2 = grid.neighbor(c2, opposite(dir), true);
        list.push(c1);
        list.push(c2);
        turns += 1;
    }
    if grid.distance(c1, c2) == 2 {
        let dx = grid.x(c1) - grid.x(c2);
        let dy = grid.y(c1) - grid.y(c2);
        let mut d = None;
        if dx == 0 {
            d = Some(if dy > 0 { 7 } else { 3 });
        }
        if dy == 0 {
            d = Some(if dx > 0 { 5 } else { 1 });
        }
        if let Some(d) = d {
            list.push(grid.neighbor(c1, d, true));
        }
    }
    list
}

/// When both cells are on the same screen line (|Δx| = |Δy|): walks along the line, without the fight rule.
fn perfect_diagonal(grid: &Grid, a: i32, b: i32, dx: i32, dy: i32) -> Vec<i32> {
    let dir = match (dx > 0, dy > 0) {
        (true, true) => 6,
        (true, false) => 4,
        (false, true) => 0,
        (false, false) => 2,
    };
    let mut list = Vec::new();
    let mut c = a;
    let mut turns = 0;
    while c != -1 && turns < 100 {
        c = grid.neighbor(c, dir, false);
        if c == b {
            return list;
        }
        list.push(c);
        turns += 1;
    }
    list
}

/// There is line of sight from `a` to `b`: no middle cell (inside the map) blocks the sight.
pub fn line_of_sight(grid: &Grid, a: i32, b: i32) -> bool {
    middle_cells(grid, a, b).into_iter().all(|c| grid.cell(c).is_none_or(|k| k.free_sight))
}

/// Shape of a spell zone (zone letter in the lang; the size comes right after).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneShape {
    /// `C`: circle (diamond) of radius `size`.
    Circle,
    /// `X`: cross with arms of `size`.
    Cross,
    /// `L`: line of `size` cells after the target, in the caster's direction.
    Line,
    /// `P` and the shapes the server does not implement (`T`, `O`, `D`, `R`): only the target cell.
    TargetOnly(char),
}

impl ZoneShape {
    pub fn from_letter(c: char) -> Self {
        match c {
            'C' => ZoneShape::Circle,
            'X' => ZoneShape::Cross,
            'L' => ZoneShape::Line,
            o => ZoneShape::TargetOnly(o),
        }
    }
}

/// Reads the zone from the lang text (`<letter><size>` with the size in the 64-symbol alphabet). None if too short.
pub fn read_zone(text: &str, position: usize) -> Option<(ZoneShape, u32)> {
    let mut cs = text.chars().skip(position);
    let shape = ZoneShape::from_letter(cs.next()?);
    let size = retro_protocol::path::alphabet_index(cs.next()?)? as u32;
    Some((shape, size))
}

/// Direction (of the four fight ones) in which `b` lies on a line from `a`, up to 65 steps; none if they are not on
/// the same line.
pub fn straight_direction(grid: &Grid, a: i32, b: i32) -> Option<u8> {
    for d in [1u8, 3, 5, 7] {
        let mut c = a;
        for _ in 0..=64 {
            if grid.neighbor(c, d, true) == b {
                return Some(d);
            }
            c = grid.neighbor(c, d, true);
        }
    }
    None
}

/// Cells hit by a zone centered on `target`, cast from `origin`. Only cells inside the map; the order is the visit
/// order and there are no repeats.
pub fn zone(grid: &Grid, target: i32, origin: i32, shape: ZoneShape, size: u32) -> Vec<i32> {
    if grid.cell(target).is_none() {
        return Vec::new();
    }
    let mut list = vec![target];
    let add = |c: i32, list: &mut Vec<i32>| {
        if grid.cell(c).is_some() && !list.contains(&c) {
            list.push(c);
        }
    };
    match shape {
        ZoneShape::Circle => {
            for _ in 0..size {
                let before = list.clone();
                for c in before {
                    for d in [1u8, 3, 5, 7] {
                        add(grid.neighbor(c, d, true), &mut list);
                    }
                }
            }
        }
        ZoneShape::Cross => {
            for d in [1u8, 3, 5, 7] {
                let mut c = target;
                for _ in 0..size {
                    c = grid.neighbor(c, d, true);
                    add(c, &mut list);
                }
            }
        }
        ZoneShape::Line => {
            let mut c = target;
            let d = straight_direction(grid, origin, target);
            for _ in 0..size {
                c = match d {
                    Some(d) => grid.neighbor(c, d, true),
                    None => -1,
                };
                add(c, &mut list);
            }
        }
        ZoneShape::TargetOnly(_) => {}
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::GridCell;

    fn grid() -> Grid {
        Grid { width: 15, height: 17, cells: vec![GridCell { active: true, movement: 2, ..Default::default() }; 510] }
    }

    fn along(g: &Grid, from: i32, d: u8, steps: u32) -> i32 {
        (0..steps).fold(from, |c, _| g.neighbor(c, d, true))
    }

    #[test]
    fn a_cell_on_a_diagonal_line_gives_that_diagonal() {
        // spec 44 §66: getDirBetweenTwoCase tries b, d, f, h (indices 1, 3, 5, 7) and walks each line
        let g = grid();
        for d in [1u8, 3, 5, 7] {
            assert_eq!(straight_direction(&g, 200, along(&g, 200, d, 3)), Some(d));
        }
    }

    #[test]
    fn a_cell_off_the_diagonal_lines_has_no_direction() {
        // two steps on two different diagonals leave every diagonal line of the origin
        let g = grid();
        let off = g.neighbor(g.neighbor(200, 1, true), 3, true);
        assert_eq!(straight_direction(&g, 200, off), None);
        assert_eq!(straight_direction(&g, 200, 200), None, "the origin itself has no direction");
    }
}
