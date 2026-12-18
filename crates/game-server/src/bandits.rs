//! The bandits (`bandidos.txt`): one group that shows up on one map of a list, now and then, and does not come back by the
//! respawn clock of the other groups. The group is a dormant fixed group on each map of the list (see
//! `monsters::Table::with_catalog`); this state decides when it wakes and where, and sees it beaten.
//!
//! The game lets 6 to 18 hours go by after the last pop before the next one, and nothing pops while the last one stands.

use crate::monsters::Monsters;

/// Shortest and longest wait, in hours, after a pop (the game draws one number from 6 to 18).
const MIN_HOURS: u64 = 6;
const MAX_HOURS: u64 = 18;
const HOUR_MS: u64 = 3_600_000;

/// The state of the bandit group.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Bandits {
    /// The maps that hold the dormant group.
    maps: Vec<u32>,
    /// The instant (server clock, ms) of the last pop; zero or less for a group that never popped.
    last_ms: i64,
    /// The map the group stands on now.
    active: Option<u32>,
}

/// Splitmix64 of a number: the draws of the state, the same for the same inputs.
pub(crate) fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Bandits {
    /// The state for the maps `monsters` holds a dormant group on, last popped at `last_ms`.
    pub fn new(monsters: &Monsters, last_ms: i64) -> Bandits {
        Bandits { maps: monsters.bandit_maps(), last_ms, active: None }
    }

    /// The instant of the last pop (0 or less: never).
    pub fn last_ms(&self) -> i64 {
        self.last_ms
    }

    /// Takes the instant of the last pop the store kept, when it is later than the one the catalog gave.
    pub fn restore(&mut self, last_ms: i64) {
        self.last_ms = self.last_ms.max(last_ms);
    }

    /// The map the group stands on, when it stands.
    pub fn active(&self) -> Option<u32> {
        self.active
    }

    /// The map the group pops on at `now_ms`, when it is time: none stands, and the last pop was never or its wait (6 to 18
    /// hours, the same for the same last pop) is over.
    pub fn due(&self, now_ms: u64) -> Option<u32> {
        if self.active.is_some() || self.maps.is_empty() {
            return None;
        }
        if self.last_ms > 0 {
            let wait = (MIN_HOURS + mix(self.last_ms as u64) % (MAX_HOURS - MIN_HOURS + 1)) * HOUR_MS;
            if (self.last_ms as u64).saturating_add(wait) > now_ms {
                return None;
            }
        }
        Some(self.maps[(mix(now_ms ^ self.last_ms as u64) % self.maps.len() as u64) as usize])
    }

    /// The group popped on `map` at `now_ms`.
    pub fn popped(&mut self, map: u32, now_ms: u64) {
        self.active = Some(map);
        self.last_ms = i64::try_from(now_ms).unwrap_or(i64::MAX);
    }

    /// The group of `map` was beaten: the wait of the next pop runs from its pop.
    pub fn beaten(&mut self, map: u32) {
        if self.active == Some(map) {
            self.active = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restart_keeps_the_later_pop_so_the_wait_is_not_drawn_again() {
        let mut state = Bandits { maps: vec![7], last_ms: 1_000, active: None };
        state.restore(500);
        assert_eq!(state.last_ms(), 1_000, "an older pop does not take the place");
        state.restore(2_000_000_000);
        assert_eq!(state.last_ms(), 2_000_000_000);
        assert_eq!(state.due(2_000_000_000 + 5 * HOUR_MS), None, "still inside the wait of the stored pop");
    }
}
