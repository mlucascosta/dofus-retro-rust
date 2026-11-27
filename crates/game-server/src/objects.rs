//! The interactive objects of the maps: the phase of each one (ready, locked, in use, not ready, readying) and the queue
//! of its changes. The phases and the frames of the `GDF` packet are the ones of spec 45 §12.2. This module only keeps
//! the state and the queue; what a change sends and gives is decided by `gather`.
use crate::timers::Timers;
use retro_protocol::map::object_state;
use std::collections::{HashMap, HashSet};

/// Phase of an interactive object. Its frame is the number the `GDF` packet sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Locked,
    InUse,
    NotReady,
    Readying,
}

impl Phase {
    pub fn frame(self) -> u32 {
        match self {
            Phase::Ready => object_state::READY,
            Phase::Locked => object_state::LOCKED,
            Phase::InUse => object_state::IN_USE,
            Phase::NotReady => object_state::NOT_READY,
            Phase::Readying => object_state::READYING,
        }
    }
}

/// One interactive cell: its graphic (the sprite of the cell, which names its animation) and its phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellObject {
    pub graphic: u32,
    pub phase: Phase,
}

/// A change that is due later. Each one names its map and cell; the instant is the one it was put at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The phase goes from `from` to `to` by itself (in use to not ready, readying to ready). Does nothing if the phase
    /// is not `from` any more.
    Frame { map: u32, cell: i32, from: Phase, to: Phase },
    /// The gathering that started at the instant is over: the reward is given and the object is in use.
    Harvest { map: u32, cell: i32, character: i64, owner: String, skill: u32, object: u32 },
    /// The object comes back: if it is still not ready, it starts to be readied.
    Respawn { map: u32, cell: i32 },
}

/// The objects of all the maps, and the queue of their changes. A map is loaded once, when it is first used.
#[derive(Debug, Default)]
pub struct MapObjects {
    cells: HashMap<(u32, i32), CellObject>,
    loaded: HashSet<u32>,
    pub timers: Timers<Event>,
}

impl MapObjects {
    pub fn is_loaded(&self, map: u32) -> bool {
        self.loaded.contains(&map)
    }

    /// Puts the interactive cells of `map` in the ready phase. Loading a map twice changes nothing.
    pub fn load(&mut self, map: u32, cells: &[(i32, u32)]) {
        if !self.loaded.insert(map) {
            return;
        }
        for &(cell, graphic) in cells {
            self.cells.insert((map, cell), CellObject { graphic, phase: Phase::Ready });
        }
    }

    pub fn get(&self, map: u32, cell: i32) -> Option<CellObject> {
        self.cells.get(&(map, cell)).copied()
    }

    /// Moves the cell to `to`. Returns false (and changes nothing) when the cell is not an object of the map.
    pub fn set_phase(&mut self, map: u32, cell: i32, to: Phase) -> bool {
        match self.cells.get_mut(&(map, cell)) {
            Some(object) => {
                object.phase = to;
                true
            }
            None => false,
        }
    }

    /// Moves the cell to `to` only when it is in `from`. Returns true when it moved.
    pub fn set_phase_from(&mut self, map: u32, cell: i32, from: Phase, to: Phase) -> bool {
        match self.cells.get_mut(&(map, cell)) {
            Some(object) if object.phase == from => {
                object.phase = to;
                true
            }
            _ => false,
        }
    }

    /// The cells of `map` that are not ready, by cell number: what a character entering the map is told.
    pub fn not_ready(&self, map: u32) -> Vec<(i32, Phase)> {
        let mut out: Vec<(i32, Phase)> = self
            .cells
            .iter()
            .filter(|((m, _), o)| *m == map && o.phase != Phase::Ready)
            .map(|((_, cell), o)| (*cell, o.phase))
            .collect();
        out.sort_by_key(|(cell, _)| *cell);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn objects() -> MapObjects {
        let mut m = MapObjects::default();
        m.load(1001, &[(200, 7500), (201, 7501)]);
        m
    }

    #[test]
    fn the_frames_are_the_ones_of_the_packet() {
        let frames: Vec<u32> = [Phase::Ready, Phase::Locked, Phase::InUse, Phase::NotReady, Phase::Readying]
            .into_iter()
            .map(Phase::frame)
            .collect();
        assert_eq!(frames, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn a_map_is_loaded_once_and_starts_ready() {
        let mut m = objects();
        assert!(m.is_loaded(1001));
        assert_eq!(m.get(1001, 200), Some(CellObject { graphic: 7500, phase: Phase::Ready }));
        assert!(m.set_phase(1001, 200, Phase::Locked));
        m.load(1001, &[(200, 9999)]);
        assert_eq!(m.get(1001, 200).map(|o| o.phase), Some(Phase::Locked), "the second load changes nothing");
    }

    #[test]
    fn cells_that_are_not_objects_of_the_map_do_not_move() {
        let mut m = objects();
        assert!(!m.set_phase(1001, 5, Phase::Locked));
        assert!(!m.set_phase(1002, 200, Phase::Locked));
        assert_eq!(m.get(1001, 5), None);
    }

    #[test]
    fn a_frame_applies_only_from_its_own_phase() {
        let mut m = objects();
        m.set_phase(1001, 200, Phase::InUse);
        assert!(!m.set_phase_from(1001, 200, Phase::Locked, Phase::NotReady), "wrong start");
        assert!(m.set_phase_from(1001, 200, Phase::InUse, Phase::NotReady));
        assert_eq!(m.get(1001, 200).map(|o| o.phase), Some(Phase::NotReady));
    }

    #[test]
    fn not_ready_lists_only_the_cells_out_of_ready_by_cell_number() {
        let mut m = objects();
        m.set_phase(1001, 201, Phase::NotReady);
        m.set_phase(1001, 200, Phase::Readying);
        assert_eq!(m.not_ready(1001), vec![(200, Phase::Readying), (201, Phase::NotReady)]);
        assert!(m.not_ready(1002).is_empty());
    }

    #[test]
    fn changes_come_out_of_the_queue_by_instant() {
        let mut m = objects();
        m.timers.schedule(500, Event::Respawn { map: 1001, cell: 200 });
        m.timers.schedule(300, Event::Frame { map: 1001, cell: 201, from: Phase::InUse, to: Phase::NotReady });
        let due = m.timers.due_entries(400);
        assert_eq!(due, vec![(300, Event::Frame { map: 1001, cell: 201, from: Phase::InUse, to: Phase::NotReady })]);
        assert_eq!(m.timers.next_due(), Some(500));
    }
}
