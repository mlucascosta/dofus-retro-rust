//! Energy of a character (spec 41 §15): the most it can have, what a lost fight takes, and what is left after it.
//!
//! A character with zero energy after a loss is dead by energy: it keeps `DEAD` (-1), the value the game gives that
//! state. Zero is never kept.

/// Energy of a character when it is full. A new character has it, and so does a line of the file without energy.
pub const MAX_ENERGY: i64 = 10_000;

/// The energy of a character dead by energy (the value the game keeps for that state).
pub const DEAD: i64 = -1;

/// Energy a lost fight takes from a character of `level`: ten for each level.
pub fn loss(level: u32) -> i64 {
    10 * i64::from(level)
}

/// Energy taken from a character that leaves or cancels a fight in its placement (spec 41 §38): the loss of a lost fight
/// and, against a collector, 3000 more. A duel takes none.
pub fn leave_loss(level: u32, against_collector: bool) -> i64 {
    loss(level) + if against_collector { 3000 } else { 0 }
}

/// The energy left after `loss` is taken from `energy`: never under zero, and a loss that reaches zero is `DEAD`.
pub fn after_loss(energy: i64, loss: i64) -> i64 {
    let left = (energy - loss).max(0);
    if left == 0 {
        DEAD
    } else {
        left
    }
}

/// Whether `energy` can be kept in a character: `DEAD`, or from zero to the maximum.
pub fn is_valid(energy: i64) -> bool {
    (DEAD..=MAX_ENERGY).contains(&energy)
}

/// The tavern maps: a character that stays in one earns energy with the time (spec 41 §15, item 7).
const TAVERNS: [u32; 19] =
    [10354, 7573, 7572, 7574, 465, 463, 6064, 461, 462, 5867, 6197, 6021, 6044, 8196, 6055, 8195, 1905, 1907, 6049];

/// Whether `map` is a tavern map.
pub fn is_tavern(map: u32) -> bool {
    TAVERNS.contains(&map)
}

/// The energy a visit to a tavern gives: one point for each second since `since_ms`, and no more than what is missing
/// to the maximum.
pub fn tavern_gain(energy: i64, since_ms: u64, now_ms: u64) -> i64 {
    let seconds = i64::try_from(now_ms.saturating_sub(since_ms) / 1000).unwrap_or(i64::MAX);
    seconds.min((MAX_ENERGY - energy).max(0))
}

/// The energy after an object or a script action adds `gain` to it: never over the maximum.
pub fn raised(energy: i64, gain: i64) -> i64 {
    (energy + gain).min(MAX_ENERGY)
}

/// The statues of the phoenix, as the game lists them to a ghost (`IH`): the map coordinates, `x;y` separated by `|`.
pub const PHOENIX_LIST: &str =
    "-11;-54|2;-12|-41;-17|5;-9|25;-4|36;5|12;12|10;19|-10;13|-14;31|-43;0|-60;-3|-58;18|24;-43|27;-33";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tavern_map_is_known_and_another_is_not() {
        assert!(is_tavern(10354));
        assert!(is_tavern(6049));
        assert!(!is_tavern(10300));
    }

    #[test]
    fn a_tavern_visit_gives_one_energy_for_each_second_up_to_the_maximum() {
        assert_eq!(tavern_gain(5000, 1_000, 61_000), 60);
        assert_eq!(tavern_gain(5000, 1_000, 1_999), 0);
        assert_eq!(tavern_gain(9990, 0, 600_000), 10);
        assert_eq!(tavern_gain(MAX_ENERGY, 0, 600_000), 0);
    }

    #[test]
    fn an_energy_gain_stops_at_the_maximum() {
        assert_eq!(raised(9000, 500), 9500);
        assert_eq!(raised(9900, 500), MAX_ENERGY);
    }

    #[test]
    fn the_phoenix_list_has_the_fifteen_statues() {
        assert_eq!(PHOENIX_LIST.split('|').count(), 15);
    }

    #[test]
    fn a_lost_fight_takes_ten_for_each_level() {
        assert_eq!(loss(1), 10);
        assert_eq!(loss(5), 50);
        assert_eq!(loss(200), 2000);
    }

    #[test]
    fn energy_left_is_what_remains_of_the_full_energy() {
        assert_eq!(after_loss(MAX_ENERGY, loss(5)), 9950);
        assert_eq!(after_loss(9950, loss(5)), 9900);
    }

    #[test]
    fn a_loss_that_reaches_zero_is_the_dead_value_and_never_zero() {
        assert_eq!(after_loss(50, 50), DEAD);
        assert_eq!(after_loss(10, 50), DEAD);
        assert_eq!(after_loss(DEAD, 50), DEAD);
    }

    #[test]
    fn only_dead_or_from_zero_to_the_maximum_is_valid() {
        assert!(is_valid(DEAD));
        assert!(is_valid(0));
        assert!(is_valid(MAX_ENERGY));
        assert!(!is_valid(-2));
        assert!(!is_valid(MAX_ENERGY + 1));
    }
}

#[cfg(test)]
mod leave_tests {
    use super::*;

    #[test]
    fn leaving_a_fight_costs_ten_per_level_and_3000_more_against_a_collector() {
        assert_eq!(leave_loss(20, false), 200);
        assert_eq!(leave_loss(20, true), 3200);
    }
}
