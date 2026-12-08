//! Logical scene (C23): what is on screen, without pixels. The core builds it from the game state; a shell turns it
//! into its own drawing. The 2D shells use [`crate::render2d`] (sheets, pages, crops); a future 3D shell would read
//! the same scene and place models on the cells. Specification: `ESPECIFICACOES/13-cena-e-desenho.md` §6.
//!
//! Nothing here names a sheet, a page, a crop or a screen pixel: places are cells (with the progress between two
//! cells while walking), looks are sprite numbers, colors and items, and animations are action names plus a clock.

use crate::animation::Animator;
use retro_protocol::ids::Color;
use retro_protocol::map::ActorKind;

/// Where an actor is: on a cell, or between two neighboring cells while walking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActorPlace {
    /// Standing on the cell.
    On(i32),
    /// Walking from `from` to `to` (neighbors); `progress` goes from 0 (on `from`) to 1 (on `to`).
    Between { from: i32, to: i32, progress: f32 },
}

impl ActorPlace {
    /// The cell used for depth and picking: the nearest of the two.
    pub fn nearest_cell(&self) -> i32 {
        match *self {
            ActorPlace::On(c) => c,
            ActorPlace::Between { from, to, progress } => {
                if progress < 0.5 {
                    from
                } else {
                    to
                }
            }
        }
    }
}

/// Mount look: sprite and three colors.
#[derive(Debug, Clone, PartialEq)]
pub struct MountLook {
    pub sprite: u32,
    pub colors: [Color; 3],
}

/// One actor as the shells see it.
#[derive(Debug, Clone, PartialEq)]
pub struct LogicalActor {
    pub id: i64,
    pub kind: Option<ActorKind>,
    pub name: String,
    pub sprite: u32,
    /// Scale in percent (width, height).
    pub scale: (u32, u32),
    pub colors: [Color; 3],
    /// Visible item numbers (weapon, hat, cape, pet, shield).
    pub accessories: Vec<Option<u32>>,
    pub mount: Option<MountLook>,
    pub place: ActorPlace,
    /// Protocol direction, 0 to 7.
    pub direction: u8,
    /// Animation action name (`static`, `walk`, `run`...).
    pub action: String,
    /// Animation clock (start, loop, stopped frame): the frame comes from it and from the time.
    pub animator: Animator,
    /// Extra clip over an NPC (the quest mark: 4 available, 6 account quest, 7 repeatable), if any.
    pub extra_clip: Option<u32>,
}

impl LogicalActor {
    /// Whether the name label goes over the actor (player characters).
    pub fn shows_name(&self) -> bool {
        matches!(self.kind, Some(ActorKind::Character { .. }))
    }
}

/// Map shown: number and the seed of the random start frames of its animated graphics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicalMap {
    pub id: u32,
    pub seed: u64,
}

/// Why a cell is highlighted: the shell picks the colour of each role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellRole {
    /// The requested walking path.
    Path,
    /// Placement: a free cell of my team.
    PlacementMine,
    /// Placement: a cell of the other team.
    PlacementEnemy,
    /// My turn: a cell I can walk to.
    Reachable,
    /// My turn: a cell the chosen spell can be cast on.
    Range,
}

/// Everything on the map at one instant.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LogicalScene {
    pub now_ms: u64,
    pub map: Option<LogicalMap>,
    /// Actors in id order.
    pub actors: Vec<LogicalActor>,
    /// Highlighted cells with their role, in order, without repeats (the first role of a cell wins).
    pub highlighted: Vec<(i32, CellRole)>,
}

impl LogicalScene {
    /// The highlighted cells that have `role`, in order.
    pub fn cells_with(&self, role: CellRole) -> Vec<i32> {
        self.highlighted.iter().filter(|(_, r)| *r == role).map(|(c, _)| *c).collect()
    }

    pub fn actor(&self, id: i64) -> Option<&LogicalActor> {
        self.actors.iter().find(|a| a.id == id)
    }
}
