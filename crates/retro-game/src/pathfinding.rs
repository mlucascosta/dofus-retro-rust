//! Path on the grid (C11): shortest path search on screen, compression into the protocol format and the rule the
//! server uses to check a requested path. Specification: `ESPECIFICACOES/12-caminho-e-visao.md`.

use crate::grid::{step_length, Grid, DIRECTIONS, FIGHT_DIRECTIONS};
use retro_protocol::ids::CellId;
use retro_protocol::path::{Direction, MovePath, Step};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashSet};

/// Longest straight segment the server accepts in one path step.
pub const LONGEST_SEGMENT: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Open {
    estimated_cost: f32,
    order: u32,
    cell: i32,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, o: &Self) -> Ordering {
        // lowest cost first; tie: the one that came in first
        o.estimated_cost.total_cmp(&self.estimated_cost).then_with(|| o.order.cmp(&self.order))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// Search options.
#[derive(Debug, Clone, Default)]
pub struct PathOptions {
    /// In a fight: only four directions and only cells with movement ≥ 2.
    pub in_fight: bool,
    /// Cells that cannot be stepped on in the middle of the path nor at the end (other fighters, for example).
    pub occupied: HashSet<i32>,
    /// Step limit (in a fight, the MP); none = no limit.
    pub max_steps: Option<usize>,
}

/// Shortest screen path from `from` to `to`, as a list of cells (without the start one). None if there is no path;
/// empty if `from == to`. Cost of each step = screen length of the step (`grid::SCREEN_STEP`).
pub fn find_path(grid: &Grid, from: i32, to: i32, o: &PathOptions) -> Option<Vec<i32>> {
    if from == to {
        return Some(Vec::new());
    }
    if !grid.walkable(to, o.in_fight) || o.occupied.contains(&to) || grid.cell(from).is_none() {
        return None;
    }
    let n = grid.count();
    let mut cost = vec![f32::INFINITY; n];
    let mut came = vec![-1i32; n];
    let mut steps = vec![0usize; n];
    let (px, py) = grid.center(to);
    let estimate = |c: i32| {
        let (x, y) = grid.center(c);
        ((x - px).powi(2) + (y - py).powi(2)).sqrt()
    };
    let mut queue = BinaryHeap::new();
    let mut order = 0u32;
    cost[from as usize] = 0.0;
    queue.push(Open { estimated_cost: estimate(from), order, cell: from });
    let directions: &[u8] = if o.in_fight { &FIGHT_DIRECTIONS } else { &DIRECTIONS };
    while let Some(Open { cell, estimated_cost, .. }) = queue.pop() {
        if cell == to {
            break;
        }
        let current = cost[cell as usize];
        if estimated_cost - estimate(cell) > current + 1e-3 {
            continue; // stale entry
        }
        if o.max_steps.is_some_and(|m| steps[cell as usize] >= m) {
            continue;
        }
        for &d in directions {
            let v = grid.neighbor(cell, d, o.in_fight);
            if v < 0 || !grid.walkable(v, o.in_fight) || o.occupied.contains(&v) {
                continue;
            }
            let new_value = current + step_length(d);
            if new_value + 1e-4 < cost[v as usize] {
                cost[v as usize] = new_value;
                came[v as usize] = cell;
                steps[v as usize] = steps[cell as usize] + 1;
                order += 1;
                queue.push(Open { estimated_cost: new_value + estimate(v), order, cell: v });
            }
        }
    }
    if came[to as usize] < 0 {
        return None;
    }
    let mut list = vec![to];
    let mut c = to;
    while came[c as usize] != from {
        c = came[c as usize];
        list.push(c);
    }
    list.reverse();
    Some(list)
}

/// Compresses the cell list (neighbors of each other, without the start one) into protocol steps: one step per
/// straight segment, with the direction and the last cell of the segment; segments longer than [`LONGEST_SEGMENT`]
/// cells are split.
pub fn compress(grid: &Grid, from: i32, cells: &[i32], in_fight: bool) -> Option<MovePath> {
    let mut steps: Vec<Step> = Vec::new();
    let (mut current, mut in_segment) = (from, 0usize);
    for &c in cells {
        let d = grid.direction_to_neighbor(current, c, in_fight)?;
        let direction = Direction::new(d)?;
        let cell = CellId(u16::try_from(c).ok()?);
        match steps.last_mut() {
            Some(p) if p.direction == direction && in_segment < LONGEST_SEGMENT => {
                p.cell = cell;
                in_segment += 1;
            }
            _ => {
                steps.push(Step { direction, cell });
                in_segment = 1;
            }
        }
        current = c;
    }
    Some(MovePath(steps))
}

/// Expands a protocol path into neighboring cells (without the start one). None if some segment does not reach its
/// cell walking straight in up to [`LONGEST_SEGMENT`] steps.
pub fn expand(grid: &Grid, from: i32, path: &MovePath, in_fight: bool) -> Option<Vec<i32>> {
    let mut out = Vec::new();
    let mut current = from;
    for p in &path.0 {
        let target = i32::from(p.cell.0);
        if target == current {
            continue;
        }
        let mut found = false;
        for _ in 0..LONGEST_SEGMENT {
            current = grid.neighbor(current, p.direction.number(), in_fight);
            if current < 0 {
                return None;
            }
            out.push(current);
            if current == target {
                found = true;
                break;
            }
        }
        if !found {
            return None;
        }
    }
    Some(out)
}

/// What the server does with a movement request outside fights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathCheck {
    /// The destination is not walkable: the request is refused (`GA;0`).
    Refused,
    /// The whole path is valid: `steps` cells to the destination.
    Accepted { steps: usize, path: MovePath },
    /// The path stops earlier: walks `steps` cells up to `cell` (a cell with an end-of-movement action, or the next one is
    /// not walkable). `path` is the cut path.
    Stopped { steps: usize, cell: i32, path: MovePath },
    /// Some segment does not reach its cell in a straight line: the server answers with a movement that stays in place.
    Invalid,
}

/// Checks a requested path the way the reference server does outside fights (see the specification): each segment is
/// walked straight, up to 64 steps; a middle cell that is not walkable stops on the previous one; a middle cell with
/// an end-of-movement action (`stopped`: map exits, for example) stops on it.
pub fn check(grid: &Grid, from: i32, path: &MovePath, stopped: &HashSet<i32>) -> PathCheck {
    let Some(destination) = path.destination().map(|c| i32::from(c.0)) else {
        return PathCheck::Invalid;
    };
    if !grid.walkable(destination, false) {
        return PathCheck::Refused;
    }
    let mut new_value: Vec<Step> = Vec::new();
    let mut current = from;
    let mut total = 0usize;
    for p in &path.0 {
        let target = i32::from(p.cell.0);
        let d = p.direction.number();
        let (mut last, mut previous) = (current, current);
        let mut result = None;
        for n in 1..=LONGEST_SEGMENT {
            let next = grid.neighbor(last, d, false);
            if next == target {
                result = Some(if grid.walkable(target, false) { Ok(n) } else { Err((n - 1, last)) });
                break;
            }
            last = next;
            if grid.cell(last).is_none() {
                continue;
            }
            if stopped.contains(&last) {
                result = Some(Err((n, last)));
                break;
            }
            if !grid.walkable(last, false) {
                result = Some(Err((n, previous)));
                break;
            }
            previous = last;
        }
        match result {
            Some(Ok(n)) => {
                total += n;
                current = target;
                new_value.push(*p);
            }
            Some(Err((n, cell))) => {
                total += n;
                new_value.push(Step { direction: p.direction, cell: CellId(u16::try_from(cell.max(0)).unwrap_or(0)) });
                return PathCheck::Stopped { steps: total, cell, path: MovePath(new_value) };
            }
            None => return PathCheck::Invalid,
        }
    }
    PathCheck::Accepted { steps: total, path: MovePath(new_value) }
}
