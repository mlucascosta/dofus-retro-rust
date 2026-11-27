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

#[cfg(test)]
mod tests {
    use super::*;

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
