//! The objects lying on the ground of the maps (spec 41 §37): one object at most on a cell, put there when a character drops
//! one (`OD`) and taken by the first character whose walk ends on the cell. The state lives in memory only, as in the game:
//! a restart of the server clears the ground.

use std::collections::BTreeMap;

/// One object on the ground.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    pub model: u32,
    pub quantity: u32,
    pub effects: String,
}

/// The objects on the ground, by map and cell.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GroundItems(BTreeMap<(u32, i32), Dropped>);

impl GroundItems {
    /// Puts an object on a cell; false (and nothing changes) when the cell already holds one.
    pub fn put(&mut self, map: u32, cell: i32, item: Dropped) -> bool {
        if self.0.contains_key(&(map, cell)) {
            return false;
        }
        self.0.insert((map, cell), item);
        true
    }

    /// Takes the object of a cell off the ground.
    pub fn take(&mut self, map: u32, cell: i32) -> Option<Dropped> {
        self.0.remove(&(map, cell))
    }

    pub fn has(&self, map: u32, cell: i32) -> bool {
        self.0.contains_key(&(map, cell))
    }

    /// The objects of a map, by cell: what a character gets when it enters the map.
    pub fn on(&self, map: u32) -> Vec<(i32, &Dropped)> {
        self.0.range((map, i32::MIN)..=(map, i32::MAX)).map(|((_, cell), item)| (*cell, item)).collect()
    }

    /// The cell a dropped object lands on: the first of the four cells below the character (the game's order: up-left,
    /// up-right, down-left, down-right in rows of the map's width) that exists, can be walked, holds no object, no character
    /// and no interactive object. None when all four are taken.
    pub fn landing(
        &self,
        map: u32,
        grid: &retro_game::grid::Grid,
        from: i32,
        occupied: &[i32],
        interactive: &[i32],
    ) -> Option<i32> {
        let w = grid.width;
        [from - w, from - w + 1, from + w - 1, from + w].into_iter().find(|&c| {
            grid.cell(c).is_some()
                && grid.walkable(c, false)
                && !self.has(map, c)
                && !occupied.contains(&c)
                && !interactive.contains(&c)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(model: u32) -> Dropped {
        Dropped { model, quantity: 2, effects: String::new() }
    }

    #[test]
    fn one_object_per_cell_and_the_first_taker_gets_it() {
        let mut ground = GroundItems::default();
        assert!(ground.put(7, 30, item(1)));
        assert!(!ground.put(7, 30, item(2)), "the cell is taken");
        assert!(ground.put(8, 30, item(3)), "another map");
        assert_eq!(ground.on(7).len(), 1);
        assert_eq!(ground.take(7, 30), Some(item(1)));
        assert_eq!(ground.take(7, 30), None);
        assert!(ground.on(7).is_empty());
    }
}
