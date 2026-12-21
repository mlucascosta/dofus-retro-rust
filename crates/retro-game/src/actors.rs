//! Actors on the map: what is known about each one (sprite, colors, accessories, mount), the ongoing movement and
//! the logical actor the shells draw ([`crate::logical`]; the 2D pieces are in [`crate::render2d`]).

use crate::animation::{select, Animator, Trigger};
use crate::grid::{step_length, Grid};
use crate::logical::{ActorPlace, LogicalActor, MountLook};
use crate::resources::Resources;
use crate::scene::Scene;
use retro_protocol::ids::Color;
use retro_protocol::map::{Actor, ActorKind};

/// Screen speeds, in pixels per millisecond, and from how many cells the actor runs. **To be checked with the
/// original client open.**
pub const WALK_SPEED: f32 = 0.07;
pub const RUN_SPEED: f32 = 0.16;
pub const RUN_FROM_CELLS: usize = 4;
/// Mount sprite (all mounts use the same one and differ by colors; client dossier).
pub const MOUNT_SPRITE: u32 = 7002;

/// Attachment slot of each accessory position in the protocol (weapon, hat, cape, pet, shield). **To be checked**.
pub const ACCESSORY_SLOT: [u8; 5] = [1, 2, 3, 4, 5];

#[derive(Debug, Clone, PartialEq)]
pub struct Mount {
    pub sprite: u32,
    pub colors: [Color; 3],
}

/// An ongoing movement: cells (the first one is the start) and when it passes each one.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveMove {
    pub cells: Vec<i32>,
    /// Instant (ms) at which it reaches each cell; the first one is the start.
    pub times: Vec<u64>,
    pub running: bool,
    /// Action number on the server (report the end, when it is the player's own character).
    pub action: u32,
}

impl ActiveMove {
    pub fn new(grid: &Grid, cells: Vec<i32>, start_ms: u64, action: u32) -> Self {
        let running = cells.len() > RUN_FROM_CELLS;
        let v = if running { RUN_SPEED } else { WALK_SPEED };
        let mut times = vec![start_ms];
        let mut t = start_ms as f32;
        for pair in cells.windows(2) {
            let d = grid.direction_to_neighbor(pair[0], pair[1], false).unwrap_or(1);
            t += step_length(d) / v;
            times.push(t.round() as u64);
        }
        ActiveMove { cells, times, running, action }
    }

    pub fn end_ms(&self) -> u64 {
        *self.times.last().unwrap_or(&0)
    }

    /// Logical place (cell, or two cells and the progress between them) and segment direction at instant `t`.
    pub fn segment(&self, grid: &Grid, t: u64) -> (ActorPlace, Option<u8>) {
        let last = *self.cells.last().unwrap_or(&0);
        if self.cells.len() < 2 || t >= self.end_ms() {
            let d =
                self.cells.len().checked_sub(2).and_then(|i| grid.direction_to_neighbor(self.cells[i], last, false));
            return (ActorPlace::On(last), d);
        }
        let i = self.times.windows(2).position(|w| t < w[1]).unwrap_or(0);
        let (a, b) = (self.cells[i], self.cells[i + 1]);
        let k = (t.saturating_sub(self.times[i])) as f32 / (self.times[i + 1] - self.times[i]).max(1) as f32;
        (ActorPlace::Between { from: a, to: b, progress: k }, grid.direction_to_neighbor(a, b, false))
    }

    /// Screen position, segment direction and nearest cell at instant `t`.
    pub fn place(&self, grid: &Grid, t: u64) -> ((f32, f32), Option<u8>, i32) {
        let (p, d) = self.segment(grid, t);
        (crate::render2d::screen_point(grid, &p), d, p.nearest_cell())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapActor {
    pub id: i64,
    pub kind: Option<ActorKind>,
    pub name: String,
    pub sprite: u32,
    /// Scale in percent (width, height).
    pub scale: (u32, u32),
    pub colors: [Color; 3],
    /// Visible items (weapon, hat, cape, pet, shield).
    pub accessories: Vec<Option<u32>>,
    pub mount: Option<Mount>,
    pub cell: i32,
    pub direction: u8,
    pub movement: Option<ActiveMove>,
    pub action: String,
    pub animator: Animator,
    /// Extra clip over an NPC (quest marks; `GM` field and `GX`).
    pub extra_clip: Option<u32>,
}

impl MapActor {
    pub fn from_protocol(a: &Actor, now_ms: u64) -> Option<Self> {
        let sprite = a.sprite()?;
        let mount = a.mount().map(|field| {
            let c: Vec<Color> = field.split(',').map(|x| Color::from_hex(x.trim()).unwrap_or_default()).collect();
            Mount {
                sprite: MOUNT_SPRITE,
                colors: [
                    c.first().copied().unwrap_or_default(),
                    c.get(1).copied().unwrap_or_default(),
                    c.get(2).copied().unwrap_or_default(),
                ],
            }
        });
        Some(MapActor {
            id: a.id()?,
            kind: a.kind(),
            name: a.name().to_owned(),
            sprite: sprite.sprite.0,
            scale: sprite.scale,
            colors: a.colors().unwrap_or([Color::NONE; 3]),
            accessories: a.accessories(),
            mount,
            cell: i32::from(a.cell()?.0),
            direction: a.direction().unwrap_or(1),
            movement: None,
            action: "static".into(),
            animator: Animator::new(now_ms, true),
            extra_clip: a.extra_clip(),
        })
    }

    /// Starts an emote (its animation plays once); 0 goes back to standing. Walking ends any emote.
    pub fn emote(&mut self, emote: u32, now_ms: u64) {
        if self.movement.is_some() {
            return;
        }
        self.action = if emote == 0 { "static".into() } else { format!("emote{emote}") };
        self.animator = Animator::new(now_ms, emote == 0);
    }

    /// Plays a one-shot action of the sprite (a cast, a hit) once, turned towards `facing` when given; the actor stands
    /// again when it ends (see [`MapActor::advance`]). Nothing while it walks.
    pub fn play(&mut self, action: &str, facing: Option<u8>, now_ms: u64) {
        if self.movement.is_some() {
            return;
        }
        if let Some(d) = facing {
            self.direction = d;
        }
        self.action = action.to_owned();
        self.animator = Animator::new(now_ms, false);
    }

    /// Starts walking along the cells (the first one is the start).
    pub fn walk(&mut self, grid: &Grid, cells: Vec<i32>, now_ms: u64, action: u32) {
        let m = ActiveMove::new(grid, cells, now_ms, action);
        self.action = if m.running { "run".into() } else { "walk".into() };
        self.animator = Animator::new(now_ms, true);
        self.movement = Some(m);
    }

    /// Advances time: returns the animation events and, if the movement has just ended, the action number.
    pub fn advance(&mut self, grid: &Grid, rec: &mut Resources, now_ms: u64) -> (Vec<Trigger>, Option<u32>) {
        let mut finished = None;
        if let Some(m) = &self.movement {
            let (_, d, _) = m.place(grid, now_ms);
            if let Some(d) = d {
                self.direction = d;
            }
            if now_ms >= m.end_ms() {
                self.cell = *m.cells.last().unwrap_or(&self.cell);
                finished = Some(m.action);
                self.movement = None;
                self.action = "static".into();
                self.animator = Animator::new(now_ms, true);
            }
        }
        let mut events = Vec::new();
        if let Some(f) = rec.sprite(self.sprite) {
            if let Some((a, _)) = select(rec.sheet(f), &self.action, self.direction, "") {
                let sheet = rec.sheet(f);
                events = self.animator.advance(&sheet.animations[a], crate::animation::PLAYER_FRAME_RATE, now_ms);
            }
            // an emote that ended becomes its held pose when the sprite has one (sitting), or standing again
            let emote = self.action.strip_prefix("emote").and_then(|n| n.parse::<u32>().ok());
            let over =
                events.contains(&Trigger::End) || select(rec.sheet(f), &self.action, self.direction, "").is_none();
            if emote.is_none() && over && Self::is_one_shot(&self.action) {
                self.action = "static".into();
                self.animator = Animator::new(now_ms, true);
            }
            if let (Some(n), true) = (emote, over) {
                let held = format!("emoteStatic{n}");
                let has_pose = select(rec.sheet(f), &held, self.direction, "").is_some();
                self.action = if has_pose { held } else { "static".into() };
                self.animator = Animator::new(now_ms, true);
            }
        }
        (events, finished)
    }

    /// The actions that play once and then give way to standing (`play`).
    fn is_one_shot(action: &str) -> bool {
        action == "hit" || action.strip_prefix("anim").is_some_and(|n| n.parse::<u32>().is_ok())
    }

    /// Logical place now.
    pub fn logical_place(&self, grid: &Grid, now_ms: u64) -> ActorPlace {
        match &self.movement {
            Some(m) => m.segment(grid, now_ms).0,
            None => ActorPlace::On(self.cell),
        }
    }

    /// Position (cell center or interpolated) and depth cell now.
    pub fn position(&self, grid: &Grid, now_ms: u64) -> ((f32, f32), i32) {
        let p = self.logical_place(grid, now_ms);
        (crate::render2d::screen_point(grid, &p), p.nearest_cell())
    }

    /// The actor as the shells see it (no pixels).
    pub fn logical(&self, grid: &Grid, now_ms: u64) -> LogicalActor {
        LogicalActor {
            id: self.id,
            kind: self.kind,
            name: self.name.clone(),
            sprite: self.sprite,
            scale: self.scale,
            colors: self.colors,
            accessories: self.accessories.clone(),
            mount: self.mount.as_ref().map(|m| MountLook { sprite: m.sprite, colors: m.colors }),
            place: self.logical_place(grid, now_ms),
            direction: self.direction,
            action: self.action.clone(),
            animator: self.animator.clone(),
            extra_clip: self.extra_clip,
        }
    }
}

/// Puts the actor in the scene (see [`crate::render2d::draw_actor`]). Returns how many pieces were added.
pub fn by_actor(
    scene: &mut Scene,
    rec: &mut Resources,
    grid: &Grid,
    a: &MapActor,
    now_ms: u64,
    offset: (f32, f32),
) -> usize {
    crate::render2d::draw_actor(scene, rec, grid, &a.logical(grid, now_ms), now_ms, offset)
}
