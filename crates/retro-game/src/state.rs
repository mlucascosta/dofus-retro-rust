//! Game state on the map: receives the server messages and the player actions, advances the clock, and tells the
//! shell what to do (send a message, load a map, play a sound). Deterministic: time comes from outside.

use crate::actors::MapActor;
use crate::grid::Grid;
use crate::logical::{LogicalMap, LogicalScene};
use crate::pathfinding::{compress, expand, find_path, PathOptions};
use crate::resources::Resources;
use crate::scene::Scene;
use crate::sound::{SoundCommand, SoundDirector};
use retro_data::destination::PlainMap;
use retro_data::sound::map_track;
use retro_protocol::ids::{MapDate, MapId, MapKey};
use retro_protocol::map::{ActorChange, InteractiveState, LearnedSpell, Stats};
use retro_protocol::path::MovePath;
use retro_protocol::{ClientMessage as C, ServerMessage as S};
use std::collections::BTreeMap;

/// What the shell must do.
#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    Send(C),
    /// Open the map (from the pack, by date; or from the original file, with the key) and call
    /// [`GameState::map_loaded`].
    LoadMap {
        map: MapId,
        data: MapDate,
        key: MapKey,
    },
    Sound(SoundCommand),
}

#[derive(Debug, Clone)]
pub struct CurrentMap {
    pub id: u32,
    pub plain: PlainMap,
    pub grid: Grid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatLine {
    pub name: String,
    pub text: String,
}

pub struct GameState {
    pub now_ms: u64,
    pub me: Option<i64>,
    pub map: Option<CurrentMap>,
    pub actors: BTreeMap<i64, MapActor>,
    pub objects: BTreeMap<u16, InteractiveState>,
    pub chat: Vec<ChatLine>,
    pub infos: Vec<String>,
    pub stats: Option<Stats>,
    pub spells: Vec<LearnedSpell>,
    pub pods: Option<(i64, i64)>,
    pub shown_path: Vec<i32>,
    pub seed: u64,
    pub sound: SoundDirector,
    /// My movement action that the server sent and that has not finished yet.
    my_movement: Option<u32>,
}

impl GameState {
    pub fn new(seed: u64) -> Self {
        GameState {
            now_ms: 0,
            me: None,
            map: None,
            actors: BTreeMap::new(),
            objects: BTreeMap::new(),
            chat: Vec::new(),
            infos: Vec::new(),
            stats: None,
            spells: Vec::new(),
            pods: None,
            shown_path: Vec::new(),
            seed,
            sound: SoundDirector::new(seed),
            my_movement: None,
        }
    }

    pub fn own_actor(&self) -> Option<&MapActor> {
        self.me.and_then(|e| self.actors.get(&e))
    }

    /// One server message.
    pub fn apply(&mut self, m: &S) -> Vec<Output> {
        let mut out = Vec::new();
        match m {
            S::SelectedCharacter(p) => self.me = Some(p.id.0),
            S::MapData { map, data, key } => {
                out.push(Output::LoadMap { map: *map, data: data.clone(), key: key.clone() })
            }
            S::MapActors(v) => {
                for x in v {
                    match x {
                        ActorChange::Enter(a) | ActorChange::Change(a) => {
                            if let Some(new_value) = MapActor::from_protocol(a, self.now_ms) {
                                self.actors.insert(new_value.id, new_value);
                            }
                        }
                        ActorChange::Leave(id) => {
                            self.actors.remove(id);
                        }
                        ActorChange::Raw(_) => {}
                    }
                }
            }
            S::Movement { action, actor, path } => {
                let Some(map) = &self.map else { return out };
                let Some(start) = path.0.first().map(|p| i32::from(p.cell.0)) else { return out };
                let rest = MovePath(path.0.iter().skip(1).copied().collect());
                let mut cells = vec![start];
                cells.extend(expand(&map.grid, start, &rest, false).unwrap_or_default());
                if let Some(a) = self.actors.get_mut(actor) {
                    a.cell = start;
                    a.walk(&map.grid, cells, self.now_ms, *action);
                }
                if Some(*actor) == self.me {
                    self.my_movement = Some(*action);
                }
            }
            S::ActionRefused => self.shown_path.clear(),
            S::MapObjects(v) => {
                for o in v {
                    self.objects.insert(o.cell.0, o.clone());
                }
            }
            S::Chat(c) => self.chat.push(ChatLine { name: c.name.clone(), text: c.text.clone() }),
            S::Info { code, params } => {
                self.infos.push(format!("{code}{}", params.as_deref().map(|p| format!(" ({p})")).unwrap_or_default()))
            }
            S::Stats(a) => self.stats = Some(a.clone()),
            S::Spells(f) => self.spells = f.clone(),
            S::Pods { used, max } => self.pods = Some((*used, *max)),
            _ => {}
        }
        out
    }

    /// The shell opened the requested map: changes map, requests the content and decides the sound.
    pub fn map_loaded(&mut self, rec: &Resources, plain: PlainMap) -> Vec<Output> {
        let track = map_track(&plain);
        let grid = Grid::from_cells(plain.width, plain.height, &plain.cells);
        self.map = Some(CurrentMap { id: plain.id, plain, grid });
        self.actors.clear();
        self.objects.clear();
        self.shown_path.clear();
        self.my_movement = None;
        let mut out = vec![Output::Send(C::RequestMapContent)];
        out.extend(self.sound.map_loaded(rec, track, self.now_ms).into_iter().map(Output::Sound));
        out
    }

    /// Advances the clock to `now_ms`: movements, animations, sound events and the end notice of my movement.
    pub fn advance(&mut self, rec: &mut Resources, now_ms: u64) -> Vec<Output> {
        self.now_ms = now_ms.max(self.now_ms);
        let mut out = Vec::new();
        let Some(map) = &self.map else { return out };
        for a in self.actors.values_mut() {
            let (events, finished) = a.advance(&map.grid, rec, self.now_ms);
            for e in events {
                if let crate::animation::Trigger::Sound { name, sound } = e {
                    if let Some(c) = self.sound.effect(rec, sound.as_deref(), &name) {
                        out.push(Output::Sound(c));
                    }
                }
            }
            if let (Some(action), true) = (finished, Some(a.id) == self.me) {
                if self.my_movement == Some(action) {
                    self.my_movement = None;
                    self.shown_path.clear();
                    out.push(Output::Send(C::ActionFinished(action)));
                }
            }
        }
        out.extend(self.sound.advance(rec, self.now_ms).into_iter().map(Output::Sound));
        out
    }

    /// The player clicked the cell: requests the path to it (if the character is standing still).
    pub fn click_cell(&mut self, cell: i32) -> Vec<Output> {
        let (Some(map), Some(me)) = (&self.map, self.own_actor()) else { return vec![] };
        if me.movement.is_some() || self.my_movement.is_some() {
            return vec![];
        }
        let from = me.cell;
        let Some(cell) = find_path(&map.grid, from, cell, &PathOptions::default()) else { return vec![] };
        if cell.is_empty() {
            return vec![];
        }
        let Some(path) = compress(&map.grid, from, &cell, false) else { return vec![] };
        self.shown_path = cell;
        vec![Output::Send(C::RequestMove(path))]
    }

    /// The player clicked a map point (original client pixels, map origin at 0, 0).
    pub fn click(&mut self, x: f32, y: f32) -> Vec<Output> {
        let Some(c) = self.map.as_ref().and_then(|m| m.grid.cell_at_point(x, y)) else { return vec![] };
        self.click_cell(c)
    }

    pub fn speak(&mut self, text: &str) -> Vec<Output> {
        if text.trim().is_empty() {
            return vec![];
        }
        vec![Output::Send(C::Speak { channel: '*', text: text.trim().to_owned() })]
    }

    /// The logical scene now (C23): map, actors on cells, animations by name, highlighted path. No pixels.
    pub fn logical_scene(&self) -> LogicalScene {
        let Some(map) = &self.map else { return LogicalScene { now_ms: self.now_ms, ..Default::default() } };
        let mut highlighted = Vec::new();
        for &c in &self.shown_path {
            if !highlighted.contains(&c) {
                highlighted.push(c);
            }
        }
        LogicalScene {
            now_ms: self.now_ms,
            map: Some(LogicalMap { id: map.id, seed: self.seed }),
            actors: self.actors.values().map(|a| a.logical(&map.grid, self.now_ms)).collect(),
            highlighted,
        }
    }

    /// Builds the 2D map scene with the actors, with the map at the origin (`offset`): the logical scene translated by
    /// [`crate::render2d::render`].
    pub fn scene(&self, rec: &mut Resources, width: u32, height: u32, offset: (f32, f32)) -> Scene {
        let logical = self.logical_scene();
        match &self.map {
            Some(map) => crate::render2d::render(&logical, &map.plain, &map.grid, rec, width, height, offset),
            None => Scene::new(width, height, crate::render2d::MAP_BACKGROUND),
        }
    }
}
