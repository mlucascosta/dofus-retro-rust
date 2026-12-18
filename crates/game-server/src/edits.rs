//! What the administration commands change while the server runs (spec 51 §10): the fight placement cells and their
//! schemas, the NPCs put on or taken off a map, the items of a shop, the monster groups put on a map, the cells that
//! capture a list, the paddock cells and the emotes. The tables the server reads at the start stay as they are (the
//! maps, the NPCs and the monsters are shared and read-only); the readers that care ask this overlay first.

use crate::monsters::Group;
use retro_protocol::map::Actor;
use std::collections::{BTreeMap, BTreeSet};

/// The two teams' placement cells of a map.
pub type Places = [Vec<i32>; 2];

/// The paddock cells a command added (spec 52 §3): where the mount stands, the door and the cells of the objects.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ParkCells {
    pub mount_cell: Option<i32>,
    pub object_cells: Vec<i32>,
}

/// The overlay of the commands.
#[derive(Debug, Default)]
pub struct Edits {
    /// Placement cells set by `ADDFIGHTPOS`, `DELFIGHTPOS`, `DELALLFIGHTPOS` and `SF`; `None` is a map left with none.
    places: BTreeMap<u32, Option<Places>>,
    /// The fight schemas (`ADDSF`): number to the cells of the two teams.
    schemas: BTreeMap<u32, Places>,
    /// The schema each map was given.
    map_schema: BTreeMap<u32, u32>,
    npcs_added: BTreeMap<u32, Vec<Actor>>,
    npcs_removed: BTreeSet<(u32, i64)>,
    /// The item models a command put on sale, and took off sale, by NPC model.
    shop_added: BTreeMap<u32, Vec<u32>>,
    shop_removed: BTreeMap<u32, BTreeSet<u32>>,
    /// The groups `SPAWN` put on a map; they come after the groups of the table.
    spawned: BTreeMap<u32, Vec<Group>>,
    /// The place `SAVETHAT` and `STRIGGER` kept for each character.
    saved: BTreeMap<i64, (u32, i32)>,
    /// Where the character stood before a private message took it to someone (`MPTOTP`).
    returns: BTreeMap<i64, (u32, i32)>,
    /// The cells a character captures while `GETCASES` is on (`None`: off).
    capture: BTreeMap<i64, Vec<i32>>,
    /// The paddock cells added by `A1`, `B1` and `C1`, by map.
    parks: BTreeMap<u32, ParkCells>,
    /// The emotes each character was given, as the bit mask of the client.
    emotes: BTreeMap<i64, u64>,
    /// The monster groups `ADDMOBSUBAREA` set on a subarea: the group text and the numbers of `GSMOBSUBAREA`.
    subarea_groups: BTreeMap<u32, String>,
    subarea_limits: BTreeMap<u32, [i32; 4]>,
}

impl Edits {
    /// The placement cells the commands gave `map`: `Some(None)` when they left it with none.
    pub fn places(&self, map: u32) -> Option<&Option<Places>> {
        self.places.get(&map)
    }

    pub fn set_places(&mut self, map: u32, places: Option<Places>) {
        self.places.insert(map, places);
    }

    /// Adds the schema made of `places`; returns its number.
    pub fn add_schema(&mut self, places: Places) -> u32 {
        let number = self.schemas.keys().next_back().map_or(1, |n| n + 1);
        self.schemas.insert(number, places);
        number
    }

    pub fn schema(&self, number: u32) -> Option<&Places> {
        self.schemas.get(&number)
    }

    pub fn schemas(&self) -> impl Iterator<Item = (u32, &Places)> {
        self.schemas.iter().map(|(n, p)| (*n, p))
    }

    /// Gives `map` the schema `number` (and its cells).
    pub fn apply_schema(&mut self, map: u32, number: u32) -> bool {
        let Some(places) = self.schemas.get(&number).cloned() else {
            return false;
        };
        self.places.insert(map, Some(places));
        self.map_schema.insert(map, number);
        true
    }

    /// The schema of `map`, if it has one.
    pub fn schema_of(&self, map: u32) -> Option<u32> {
        self.map_schema.get(&map).copied()
    }

    /// `map` has no schema any more; true when it had one.
    pub fn drop_schema_of(&mut self, map: u32) -> bool {
        self.map_schema.remove(&map).is_some()
    }

    /// Every map that has schema `from` takes schema `to`; how many were changed.
    /// Drops the schema `number` and the maps that had it keep their cells.
    pub fn remove_schema(&mut self, number: u32) {
        self.schemas.remove(&number);
        self.map_schema.retain(|_, n| *n != number);
    }

    pub fn replace_schema(&mut self, from: u32, to: u32) -> usize {
        let maps: Vec<u32> = self.map_schema.iter().filter(|(_, n)| **n == from).map(|(m, _)| *m).collect();
        for map in &maps {
            self.apply_schema(*map, to);
        }
        maps.len()
    }

    /// The NPCs of the table on `map` with the added ones and without the taken off.
    pub fn npcs_on(&self, map: u32, table: &[Actor]) -> Vec<Actor> {
        let mut out: Vec<Actor> = table
            .iter()
            .filter(|a| !a.id().is_some_and(|id| self.npcs_removed.contains(&(map, id))))
            .cloned()
            .collect();
        out.extend(self.npcs_added.get(&map).into_iter().flatten().cloned());
        out
    }

    /// Puts `npc` on `map`.
    pub fn add_npc(&mut self, map: u32, npc: Actor) {
        self.npcs_added.entry(map).or_default().push(npc);
    }

    /// Takes the NPC `id` off `map` (one that came from the table, or one added). False when it is not there.
    pub fn remove_npc(&mut self, map: u32, id: i64, table: &[Actor]) -> bool {
        if let Some(list) = self.npcs_added.get_mut(&map) {
            if let Some(k) = list.iter().position(|a| a.id() == Some(id)) {
                list.remove(k);
                return true;
            }
        }
        table.iter().any(|a| a.id() == Some(id)) && self.npcs_removed.insert((map, id))
    }

    /// The item models the NPC model sells once the commands are counted: the ones of the table (`base`), without the
    /// taken off, then the added ones.
    pub fn shop_items(&self, model: u32, base: &[u32]) -> Vec<u32> {
        let off = self.shop_removed.get(&model);
        let mut out: Vec<u32> = base.iter().copied().filter(|i| !off.is_some_and(|o| o.contains(i))).collect();
        for item in self.shop_added.get(&model).into_iter().flatten() {
            if !out.contains(item) {
                out.push(*item);
            }
        }
        out
    }

    /// Whether a command put `item` on sale at the NPC model.
    pub fn shop_has_added(&self, model: u32, item: u32) -> bool {
        self.shop_added.get(&model).is_some_and(|l| l.contains(&item))
    }

    pub fn add_shop_item(&mut self, model: u32, item: u32) {
        if let Some(off) = self.shop_removed.get_mut(&model) {
            off.remove(&item);
        }
        let list = self.shop_added.entry(model).or_default();
        if !list.contains(&item) {
            list.push(item);
        }
    }

    pub fn remove_shop_item(&mut self, model: u32, item: u32) {
        if let Some(list) = self.shop_added.get_mut(&model) {
            list.retain(|i| *i != item);
        }
        self.shop_removed.entry(model).or_default().insert(item);
    }

    /// The groups put on `map` by `SPAWN`.
    pub fn spawned(&self, map: u32) -> &[Group] {
        self.spawned.get(&map).map_or(&[], Vec::as_slice)
    }

    pub fn add_spawned(&mut self, map: u32, group: Group) {
        self.spawned.entry(map).or_default().push(group);
    }

    /// Takes the groups of `map` off; how many there were.
    pub fn clear_spawned(&mut self, map: u32) -> usize {
        self.spawned.remove(&map).map_or(0, |l| l.len())
    }

    pub fn save_place(&mut self, character: i64, place: (u32, i32)) {
        self.saved.insert(character, place);
    }

    pub fn saved_place(&self, character: i64) -> Option<(u32, i32)> {
        self.saved.get(&character).copied()
    }

    pub fn note_return(&mut self, character: i64, place: (u32, i32)) {
        self.returns.insert(character, place);
    }

    /// Takes the places the characters were taken from by a private message.
    pub fn take_returns(&mut self) -> Vec<(i64, (u32, i32))> {
        std::mem::take(&mut self.returns).into_iter().collect()
    }

    /// Turns the capture of cells of `character` on (true) or off, giving back what it captured.
    pub fn toggle_capture(&mut self, character: i64) -> Option<Vec<i32>> {
        match self.capture.remove(&character) {
            Some(cells) => Some(cells),
            None => {
                self.capture.insert(character, Vec::new());
                None
            }
        }
    }

    /// The character stepped on `cell`: kept when the capture is on.
    pub fn capture_cell(&mut self, character: i64, cell: i32) {
        if let Some(cells) = self.capture.get_mut(&character) {
            if !cells.contains(&cell) {
                cells.push(cell);
            }
        }
    }

    pub fn capturing(&self, character: i64) -> bool {
        self.capture.contains_key(&character)
    }

    /// The cells captured so far, without turning it off.
    pub fn captured(&self, character: i64) -> Vec<i32> {
        self.capture.get(&character).cloned().unwrap_or_default()
    }

    pub fn park_mut(&mut self, map: u32) -> &mut ParkCells {
        self.parks.entry(map).or_default()
    }

    pub fn park(&self, map: u32) -> Option<&ParkCells> {
        self.parks.get(&map)
    }

    /// The emote mask of `character` with `emote` added (emote `n` is bit `n - 1`); None for an emote out of range.
    pub fn add_emote(&mut self, character: i64, emote: u32) -> Option<u64> {
        if !(1..=63).contains(&emote) {
            return None;
        }
        let mask = self.emotes.entry(character).or_default();
        *mask |= 1 << (emote - 1);
        Some(*mask)
    }

    pub fn emotes_of(&self, character: i64) -> u64 {
        self.emotes.get(&character).copied().unwrap_or(0)
    }

    pub fn set_subarea_group(&mut self, subarea: u32, group: &str) {
        self.subarea_groups.insert(subarea, group.to_owned());
    }

    pub fn subarea_group(&self, subarea: u32) -> Option<&str> {
        self.subarea_groups.get(&subarea).map(String::as_str)
    }

    pub fn set_subarea_limits(&mut self, subarea: u32, limits: [i32; 4]) {
        self.subarea_limits.insert(subarea, limits);
    }

    pub fn subarea_limits(&self, subarea: u32) -> Option<[i32; 4]> {
        self.subarea_limits.get(&subarea).copied()
    }
}
