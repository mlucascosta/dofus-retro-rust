//! Diamond grid of the map: coordinates, neighbors, edges, distance, and the cell under a screen point.
//! Specification: `ESPECIFICACOES/12-caminho-e-visao.md`.
//!
//! The math uses signed integers and division truncating toward zero, like the reference server, so that cells
//! outside the grid (negative numbers) give the same results in the sight and zone rules.

use retro_data::map::{screen_position, Cell};

/// The eight protocol directions (`a` to `h`). In a fight only the four screen diagonals are valid (`b`, `d`, `f`,
/// `h`).
pub const DIRECTIONS: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
/// The four directions valid in a fight.
pub const FIGHT_DIRECTIONS: [u8; 4] = [1, 3, 5, 7];

/// Opposite direction (`a`↔`e`, `b`↔`f`, ...).
pub fn opposite(d: u8) -> u8 {
    (d + 4) % 8
}

/// What the grid needs to know about each cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GridCell {
    pub active: bool,
    /// 0 = not walkable; 1 = walkable only outside fights; 2 or more = always walkable.
    pub movement: u8,
    /// Lets line of sight through.
    pub free_sight: bool,
    pub height: u8,
    /// Has a layer-2 object marked as interactive.
    pub interactive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    pub width: i32,
    pub height: i32,
    pub cells: Vec<GridCell>,
}

impl Grid {
    pub fn from_cells(width: u32, height: u32, cells: &[Cell]) -> Self {
        let cells = cells
            .iter()
            .map(|c| {
                let k = c.fields();
                GridCell {
                    active: k.active,
                    movement: k.movement,
                    free_sight: k.line_of_sight,
                    height: k.height,
                    interactive: k.interactive,
                }
            })
            .collect();
        Grid { width: width as i32, height: height as i32, cells }
    }

    pub fn count(&self) -> usize {
        self.cells.len()
    }

    /// The cell, if the number is inside the map.
    pub fn cell(&self, c: i32) -> Option<&GridCell> {
        usize::try_from(c).ok().and_then(|i| self.cells.get(i))
    }

    /// `x` coordinate of the cell in the straight-row grid (the server rule; also valid for numbers outside the map,
    /// which show up in the sight rules).
    pub fn x(&self, c: i32) -> i32 {
        (c - (self.width - 1) * self.y(c)) / self.width
    }

    /// `y` coordinate of the cell.
    pub fn y(&self, c: i32) -> i32 {
        let w = self.width;
        let double_line = c / (2 * w - 1);
        let rest = c - double_line * (2 * w - 1);
        double_line - rest % w
    }

    /// Distance in grid steps: |Δx| + |Δy|.
    pub fn distance(&self, a: i32, b: i32) -> i32 {
        if a == b {
            return 0;
        }
        (self.x(a) - self.x(b)).abs() + (self.y(a) - self.y(b)).abs()
    }

    /// Cell on the edge of the diamond that forms the map (the server never lets anyone step on them).
    pub fn on_edge(&self, c: i32) -> bool {
        let w = self.width;
        let t = 2 * w - 1;
        let y = (c % t) % w - c / t;
        let x = (c + y * (w - 1)) / w;
        let (diff, sum) = (x - y, x + y);
        diff == 0 || sum == 2 * (w - 1) || diff == 2 * (self.height - 1) || sum == 0
    }

    /// The neighbor in direction `d` (0 to 7), or -1 if the direction is not valid (in a fight, the four screen-straight
    /// ones) or if the neighbor falls on the edge. Does not check whether the number is inside the map.
    pub fn neighbor(&self, c: i32, d: u8, in_fight: bool) -> i32 {
        let w = self.width;
        let straight = d % 2 == 0;
        if in_fight && straight {
            return -1;
        }
        let v = match d {
            0 => c + 1,
            1 => c + w,
            2 => c + 2 * w - 1,
            3 => c + w - 1,
            4 => c - 1,
            5 => c - w,
            6 => c - (2 * w - 1),
            7 => c - w + 1,
            _ => return -1,
        };
        if self.on_edge(v) {
            -1
        } else {
            v
        }
    }

    /// Walkable on the grid: active and with movement (outside fights any movement > 0; in a fight, 2 or more).
    pub fn walkable(&self, c: i32, in_fight: bool) -> bool {
        self.cell(c).is_some_and(|k| k.active && if in_fight { k.movement >= 2 } else { k.movement > 0 })
    }

    /// Direction from `a` to a neighbor `b`, if they are neighbors.
    pub fn direction_to_neighbor(&self, a: i32, b: i32, in_fight: bool) -> Option<u8> {
        DIRECTIONS.into_iter().find(|&d| self.neighbor(a, d, in_fight) == b)
    }

    /// Direction faced when looking from `a` to `b` (to turn the avatar): the one of the eight whose screen step best
    /// aligns with the vector from `a` to `b`.
    pub fn facing(&self, a: i32, b: i32) -> u8 {
        let (ax, ay) = self.center(a);
        let (bx, by) = self.center(b);
        let (dx, dy) = (bx - ax, by - ay);
        if dx == 0.0 && dy == 0.0 {
            return 1;
        }
        let mut best = (f32::MIN, 1u8);
        for d in DIRECTIONS {
            let (px, py) = SCREEN_STEP[d as usize];
            let n = (px * px + py * py).sqrt();
            let p = (dx * px + dy * py) / n;
            if p > best.0 {
                best = (p, d);
            }
        }
        best.1
    }

    /// Cell center on screen (original client pixels), counting the ground height.
    pub fn center(&self, c: i32) -> (f32, f32) {
        let height = self.cell(c).map_or(7, |k| k.height);
        screen_position(usize::try_from(c).unwrap_or(0), self.width as u32, height)
    }

    /// The active cell whose diamond contains the point (original client pixels). If there is more than one (different
    /// heights), the front one (higher number).
    pub fn cell_at_point(&self, x: f32, y: f32) -> Option<i32> {
        let mut found = None;
        for (i, k) in self.cells.iter().enumerate() {
            if !k.active {
                continue;
            }
            let (cx, cy) = self.center(i as i32);
            if ((x - cx).abs() / (CELL_WIDTH / 2.0) + (y - cy).abs() / (CELL_HEIGHT / 2.0)) <= 1.0 {
                found = Some(i as i32);
            }
        }
        found
    }
}

/// Diamond of each cell on the original client screen, in pixels.
pub const CELL_WIDTH: f32 = 53.0;
pub const CELL_HEIGHT: f32 = 27.0;

/// Screen offset of one step in each direction (original client pixels).
pub const SCREEN_STEP: [(f32, f32); 8] =
    [(53.0, 0.0), (26.5, 13.5), (0.0, 27.0), (-26.5, 13.5), (-53.0, 0.0), (-26.5, -13.5), (0.0, -27.0), (26.5, -13.5)];

/// Screen length of one step in each direction (the path cost and the walking time).
pub fn step_length(d: u8) -> f32 {
    let (x, y) = SCREEN_STEP[usize::from(d % 8)];
    (x * x + y * y).sqrt()
}
