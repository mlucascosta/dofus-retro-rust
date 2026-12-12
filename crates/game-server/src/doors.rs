//! Sliding doors of the maps (spec 50 §7, P-M2): a rock that blocks a cell until a character steps on a trigger cell, stays
//! open for a time, then closes by itself. The first dungeon has one on map 10352 (the rock of cell 98 over the way to the
//! keeper; three slabs open it for 30 seconds).
//!
//! The pack file `portas.txt` has one door per line: `map|door cell|trigger cells (comma)|players required|open ms|opening
//! ms|closing ms`. Empty lines and lines starting with `#` are skipped; a line that does not read refuses the whole text.
//!
//! The states, as the reference runs them: closed (frame 1); when the walk of a character ends on a trigger cell and at
//! least `required` trigger cells have someone on them, a closed door starts opening (frame 2, `opening ms`), then stands
//! open (frame 3: the cell walks as ground of kind 4, and the client is told by `GDC`) until `open ms` after the trigger,
//! then closes (frame 4, `closing ms`) and is closed again. A trigger while the door is in any other state does nothing.
//! The phase is a function of the instant of the trigger, so a walk is judged exactly; the frames go to the map from the
//! clock of the server (`tick`).
use crate::presence::Presence;
use crate::timers::Timers;
use retro_game::grid::Grid;
use retro_protocol::ids::CellId;
use retro_protocol::map::InteractiveState;
use retro_protocol::server::ServerMessage;
use std::collections::BTreeMap;
use std::path::Path;

/// The file of the doors, in the folder of the gathering tables.
pub const DOORS_FILE: &str = "portas.txt";

/// Frames of a door, as the client draws them.
const FRAME_CLOSED: u32 = 1;
const FRAME_OPENING: u32 = 2;
const FRAME_OPEN: u32 = 3;
const FRAME_CLOSING: u32 = 4;

/// Ground kind of the door cell while it stands open.
const OPEN_MOVEMENT: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Closed,
    Opening,
    Open,
    Closing,
}

impl Phase {
    pub fn frame(self) -> u32 {
        match self {
            Phase::Closed => FRAME_CLOSED,
            Phase::Opening => FRAME_OPENING,
            Phase::Open => FRAME_OPEN,
            Phase::Closing => FRAME_CLOSING,
        }
    }
}

/// One door and what opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Door {
    pub map: u32,
    pub cell: i32,
    pub triggers: Vec<i32>,
    pub required: usize,
    pub open_ms: u64,
    pub opening_ms: u64,
    pub closing_ms: u64,
}

impl Door {
    /// The phase `elapsed` milliseconds after the trigger.
    pub fn phase_after(&self, elapsed: u64) -> Phase {
        if elapsed >= self.open_ms.saturating_add(self.closing_ms) {
            Phase::Closed
        } else if elapsed >= self.open_ms {
            Phase::Closing
        } else if elapsed >= self.opening_ms {
            Phase::Open
        } else {
            Phase::Opening
        }
    }
}

/// The doors and the state of each one that was triggered.
#[derive(Debug, Default)]
pub struct Doors {
    defs: BTreeMap<u32, Vec<Door>>,
    /// Instant of the trigger of each door that is not closed, by (map, door cell).
    since: BTreeMap<(u32, i32), u64>,
    /// The changes of phase to tell the maps: (map, door cell, phase reached).
    timers: Timers<(u32, i32, Phase)>,
}

impl Doors {
    /// Reads the doors of a text.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut out = Doors::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("{DOORS_FILE} line {}: {msg}", number + 1);
            let f: Vec<&str> = line.split('|').collect();
            let [map, cell, triggers, required, open, opening, closing] = f.as_slice() else {
                return Err(at("expected 7 fields"));
            };
            let num = |s: &str| s.parse::<u64>().map_err(|_| at("a field is not a number"));
            let cells = triggers
                .split(',')
                .map(|c| c.parse::<i32>().map_err(|_| at("a trigger is not a cell")))
                .collect::<Result<Vec<_>, _>>()?;
            let door = Door {
                map: num(map)? as u32,
                cell: num(cell)? as i32,
                triggers: cells,
                required: num(required)? as usize,
                open_ms: num(open)?,
                opening_ms: num(opening)?,
                closing_ms: num(closing)?,
            };
            if door.triggers.is_empty() || door.required == 0 {
                return Err(at("a door needs a trigger and at least one player"));
            }
            let doors = out.defs.entry(door.map).or_default();
            if doors.iter().any(|d| d.cell == door.cell) {
                return Err(at("this door is given twice"));
            }
            doors.push(door);
        }
        Ok(out)
    }

    /// Reads the doors from the folder of the gathering tables. No folder, or no file, gives no doors.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(DOORS_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn len(&self) -> usize {
        self.defs.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    /// The phase of a door of `map` at `now` (closed when it was never triggered or has closed again).
    pub fn phase(&self, map: u32, cell: i32, now: u64) -> Phase {
        let (Some(door), Some(since)) = (self.door(map, cell), self.since.get(&(map, cell))) else {
            return Phase::Closed;
        };
        door.phase_after(now.saturating_sub(*since))
    }

    fn door(&self, map: u32, cell: i32) -> Option<&Door> {
        self.defs.get(&map)?.iter().find(|d| d.cell == cell)
    }

    /// The grid of `map` with its open doors walkable (the cell as ground of kind 4); none when no door of it stands open.
    pub fn walkable(&self, map: u32, now: u64, grid: &Grid) -> Option<Grid> {
        let open: Vec<i32> = self
            .defs
            .get(&map)?
            .iter()
            .filter(|d| self.phase(map, d.cell, now) == Phase::Open)
            .map(|d| d.cell)
            .collect();
        if open.is_empty() {
            return None;
        }
        let mut grid = grid.clone();
        for cell in open {
            if let Some(c) = usize::try_from(cell).ok().and_then(|c| grid.cells.get_mut(c)) {
                c.movement = OPEN_MOVEMENT;
            }
        }
        Some(grid)
    }

    /// The walk of a character ended on `cell` of `map` (it is already in the presence of the map): a closed door whose
    /// trigger this is, with enough trigger cells occupied, starts to open, and the map is told.
    pub fn stepped(&mut self, presence: &Presence, maps: &crate::maps::MapIndex, map: u32, cell: i32, now: u64) {
        let Some(doors) = self.defs.get(&map) else { return };
        let occupied = presence.player_cells(map);
        let mut started = Vec::new();
        for door in doors.iter().filter(|d| d.triggers.contains(&cell)) {
            let busy = door.triggers.iter().filter(|t| occupied.contains(t)).count();
            if busy >= door.required && !self.since.contains_key(&(map, door.cell)) {
                started.push(door.clone());
            }
        }
        for door in started {
            self.since.insert((map, door.cell), now);
            for (after, phase) in [
                (door.opening_ms, Phase::Open),
                (door.open_ms, Phase::Closing),
                (door.open_ms.saturating_add(door.closing_ms), Phase::Closed),
            ] {
                self.timers.schedule(now.saturating_add(after), (map, door.cell, phase));
            }
            show(presence, maps, map, door.cell, Phase::Opening);
        }
    }

    /// Brings the due changes of phase, in order, and tells the players of the maps.
    pub fn tick(&mut self, presence: &Presence, maps: &crate::maps::MapIndex, now: u64) {
        for (map, cell, phase) in self.timers.due(now) {
            if phase == Phase::Closed {
                self.since.remove(&(map, cell));
            }
            show(presence, maps, map, cell, phase);
        }
    }

    /// What a character entering `map` is told of the doors that are not closed: the open cells (`GDC`), then the frames
    /// (`GDF`), in the order of the reference.
    pub fn entry_messages(&self, maps: &crate::maps::MapIndex, map: u32, now: u64) -> Vec<ServerMessage> {
        let mut changes = Vec::new();
        let mut frames = Vec::new();
        for door in self.defs.get(&map).into_iter().flatten() {
            let phase = self.phase(map, door.cell, now);
            if phase == Phase::Closed {
                continue;
            }
            if phase == Phase::Open {
                changes.extend(cell_change(maps, map, door.cell, true));
            }
            frames.push(frame(door.cell, phase));
        }
        if !frames.is_empty() {
            changes.push(ServerMessage::MapObjects(frames));
        }
        changes
    }
}

fn frame(cell: i32, phase: Phase) -> InteractiveState {
    InteractiveState { cell: CellId(cell as u16), state: phase.frame(), interactive: Some(false) }
}

/// The `GDC` of a door cell: open (ground of kind 4, the mask names the movement field) or as the map has it.
fn cell_change(maps: &crate::maps::MapIndex, map: u32, cell: i32, open: bool) -> Option<ServerMessage> {
    let mut raw = maps.raw_cell(map, cell)?;
    if open {
        raw.raw[2] = (raw.raw[2] & 7) | (OPEN_MOVEMENT << 3);
    }
    let mask = if open { "800" } else { "0" };
    Some(ServerMessage::CellChange {
        cell: CellId(cell as u16),
        data: format!("{}{mask}", raw.text()),
        permanent: true,
    })
}

/// Tells the players of `map` that the door reached `phase`: the cell first when it opens or closes (`GDC`), then the frame.
fn show(presence: &Presence, maps: &crate::maps::MapIndex, map: u32, cell: i32, phase: Phase) {
    let change = match phase {
        Phase::Open => cell_change(maps, map, cell, true),
        Phase::Closing | Phase::Closed => cell_change(maps, map, cell, false),
        Phase::Opening => None,
    };
    for message in change.into_iter().chain([ServerMessage::MapObjects(vec![frame(cell, phase)])]) {
        presence.send_to_map(map, None, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROCK: &str = "10352|98|299,327,355|1|30000|3333|3700\n";

    #[test]
    fn a_door_line_reads_and_a_bad_one_refuses_the_text() {
        let doors = Doors::parse(&format!("# portas\n{ROCK}")).unwrap();
        assert_eq!(doors.len(), 1);
        assert_eq!(
            doors.door(10352, 98),
            Some(&Door {
                map: 10352,
                cell: 98,
                triggers: vec![299, 327, 355],
                required: 1,
                open_ms: 30000,
                opening_ms: 3333,
                closing_ms: 3700
            })
        );
        assert!(Doors::parse("10352|98|299|1|30000|3333\n").is_err(), "six fields");
        assert!(Doors::parse("10352|98|x|1|30000|3333|3700\n").is_err(), "a trigger that is not a cell");
        assert!(Doors::parse("10352|98|299|0|30000|3333|3700\n").is_err(), "no player needed");
        assert!(Doors::parse(&format!("{ROCK}{ROCK}")).is_err(), "the same door twice");
        assert!(Doors::load(None).unwrap().is_empty());
    }

    #[test]
    fn the_phase_follows_the_time_since_the_trigger() {
        let door = &Doors::parse(ROCK).unwrap().defs[&10352][0].clone();
        let at = |ms| door.phase_after(ms);
        assert_eq!(at(0), Phase::Opening);
        assert_eq!(at(3332), Phase::Opening);
        assert_eq!(at(3333), Phase::Open);
        assert_eq!(at(29_999), Phase::Open, "open for 30 seconds counted from the trigger");
        assert_eq!(at(30_000), Phase::Closing);
        assert_eq!(at(33_699), Phase::Closing);
        assert_eq!(at(33_700), Phase::Closed);
        assert_eq!([Phase::Closed, Phase::Opening, Phase::Open, Phase::Closing].map(Phase::frame), [1, 2, 3, 4]);
    }

    fn walls() -> Grid {
        use retro_game::grid::GridCell;
        let ground = GridCell { active: true, movement: 4, free_sight: true, height: 7, interactive: false };
        let mut cells = vec![ground; 400];
        cells[98].movement = 0;
        Grid { width: 15, height: 17, cells }
    }

    #[test]
    fn only_an_open_door_is_walkable() {
        let mut doors = Doors::parse(ROCK).unwrap();
        let grid = walls();
        assert!(doors.walkable(10352, 0, &grid).is_none(), "never triggered");
        doors.since.insert((10352, 98), 1_000);
        assert!(doors.walkable(10352, 1_000, &grid).is_none(), "opening");
        let open = doors.walkable(10352, 5_000, &grid).expect("open");
        assert_eq!(open.cells[98].movement, 4);
        assert_eq!(grid.cells[98].movement, 0, "the grid of the map is not changed");
        assert!(doors.walkable(10352, 31_000, &grid).is_none(), "closing");
        assert!(doors.walkable(10352, 40_000, &grid).is_none(), "closed again");
        assert!(doors.walkable(1, 5_000, &grid).is_none(), "another map");
    }
}
