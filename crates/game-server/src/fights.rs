//! The fights of the server, by id. They live here, shared by all the connections (as the presence and the trades do),
//! and a session keeps only the id of its fight: another connection can then reach a fight it did not start (the
//! group rules of spec 41 §4x need it).

use crate::fight::Fight;
use std::collections::HashMap;

/// Id of a fight, unique while the server runs (the first one is 1).
pub type FightId = u32;

/// The fights in progress, by id.
#[derive(Default)]
pub struct Fights {
    last: FightId,
    fights: HashMap<FightId, Fight>,
}

impl Fights {
    /// Registers `fight` and returns its id.
    pub fn create(&mut self, fight: Fight) -> FightId {
        self.last += 1;
        self.fights.insert(self.last, fight);
        self.last
    }

    /// The ids of the fights in progress (the clock of the fights walks them).
    pub fn ids(&self) -> Vec<FightId> {
        self.fights.keys().copied().collect()
    }

    /// The fight `id`, None once it is over (or never was).
    pub fn get(&self, id: FightId) -> Option<&Fight> {
        self.fights.get(&id)
    }

    /// The fight `id` to act on, None once it is over (or never was).
    pub fn get_mut(&mut self, id: FightId) -> Option<&mut Fight> {
        self.fights.get_mut(&id)
    }

    /// The fight that character `hero` is in (a fight of several characters is found by any of them), None outside one.
    /// A character that left its fight dead is in none (spec 41 §11 and §12).
    pub fn find_by_hero(&self, hero: i64) -> Option<FightId> {
        self.fights.iter().find(|(_, f)| f.heroes.contains(&hero) && !f.has_left(hero)).map(|(id, _)| *id)
    }

    /// Takes the fight `id` out of the registry (its end).
    pub fn remove(&mut self, id: FightId) -> Option<Fight> {
        self.fights.remove(&id)
    }
}
