//! What changes from one class to another in the base values of a character (spec 41 §3d). The classes are 1 to 12.

/// The class that has more prospection (class 3).
const PROSPECTING_BREED: u16 = 3;

/// The class whose life counts double in the initiative and gives two life points for each characteristic point (11).
const LIFE_BREED: u16 = 11;

/// Prospection a character of `breed` has before the worn objects: 120 for class 3 and 100 for the others.
pub fn base_prospecting(breed: u16) -> i64 {
    if breed == PROSPECTING_BREED {
        120
    } else {
        100
    }
}

/// Life points one point of base vitality gives: 2 for class 11, 1 for the others.
pub fn vitality_gain(breed: u16) -> i64 {
    if breed == LIFE_BREED {
        2
    } else {
        1
    }
}

/// The initiative of a character outside a fight, from the life it has now and at most, the initiative the objects give
/// and the sum of strength, intelligence, chance and agility (with the objects). The life counts without its first 55
/// points, divided by 4 (by 8 for class 11), and the whole is scaled by the part of the life that is left.
pub fn initiative(breed: u16, life: i64, max_life: i64, from_objects: i64, characteristics: i64) -> i64 {
    let (max, now) = (max_life - 55, life - 55);
    if max == 0 {
        return 1;
    }
    let divisor = if breed == LIFE_BREED { 8 } else { 4 };
    let coef = (max / divisor + from_objects + characteristics) as f64;
    ((coef * now as f64 / max as f64) as i64).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_three_has_a_prospection_of_120_and_the_others_100() {
        assert_eq!(base_prospecting(3), 120);
        assert_eq!(base_prospecting(1), 100);
        assert_eq!(base_prospecting(12), 100);
    }

    #[test]
    fn class_eleven_gives_two_life_for_each_vitality_point() {
        assert_eq!(vitality_gain(11), 2);
        assert_eq!(vitality_gain(4), 1);
    }

    #[test]
    fn initiative_scales_with_the_life_left_and_halves_the_life_part_for_class_eleven() {
        assert_eq!(initiative(1, 255, 255, 0, 40), 90);
        assert_eq!(initiative(11, 255, 255, 0, 40), 65);
        assert_eq!(initiative(1, 155, 255, 0, 40), 45);
    }

    #[test]
    fn initiative_is_never_under_zero_and_is_one_without_life_part() {
        assert_eq!(initiative(1, 40, 255, 0, 0), 0);
        assert_eq!(initiative(1, 55, 55, 0, 10), 1);
    }
}
