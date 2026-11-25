//! Jobs and gathering: the rules of harvesting a resource object, rolled as the reference does (spec 45). These are
//! pure functions: the caller gives the level, the minimum level of the skill and a seed for each draw. The session does
//! not call them yet: it needs the table of gathering skills (minimum level, item, experience and respawn of each one),
//! which the generated data does not carry (spec 45 §4).

/// Gathering time when the character is at the minimum of the skill: 12 seconds, less 100 milliseconds for each level above it.
pub const GATHER_BASE_MS: u64 = 12_000;
/// What each level above the minimum takes off the gathering time.
pub const GATHER_STEP_MS: u64 = 100;
/// Shortest respawn of a gathered resource, counted from the reward.
pub const RESPAWN_MIN_MS: u64 = 6_000;
/// Longest respawn of a gathered resource, counted from the reward.
pub const RESPAWN_MAX_MS: u64 = 10_000;

/// Whether a character can use a skill that needs `min_level`. A job the character does not know (level 0) is refused,
/// even when the skill needs nothing: the reference refuses it before it checks the level.
pub fn meets_level(job_level: u32, min_level: u32) -> bool {
    job_level > 0 && job_level >= min_level
}

/// Milliseconds a gathering takes, or None when the level is not enough. The difference is `job_level - min_level`, and
/// the reference does not clamp it: the subtraction saturates here only so a level above 100 cannot wrap around.
pub fn gather_time_ms(job_level: u32, min_level: u32) -> Option<u64> {
    if !meets_level(job_level, min_level) {
        return None;
    }
    let diff = u64::from(job_level - min_level);
    Some(GATHER_BASE_MS.saturating_sub(GATHER_STEP_MS * diff))
}

/// How many units a gathering gives: a whole number from 1 to `2 + difference / 5` (the division rounds down), both ends
/// included, drawn with `seed`. None when the level is not enough.
pub fn gather_quantity(job_level: u32, min_level: u32, seed: u64) -> Option<i64> {
    if !meets_level(job_level, min_level) {
        return None;
    }
    let diff = i64::from(job_level - min_level);
    Some(between(1, 2 + diff / 5, seed))
}

/// Milliseconds until a gathered resource is back: a whole number from [`RESPAWN_MIN_MS`] to [`RESPAWN_MAX_MS`], both
/// ends included, drawn with `seed`.
pub fn respawn_ms(seed: u64) -> u64 {
    between(RESPAWN_MIN_MS as i64, RESPAWN_MAX_MS as i64, seed) as u64
}

/// The tool a gathering needs: a kind of tool (the tool type of the job), or one of a list of item ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolRule {
    Kind(u32),
    Ids(Vec<u32>),
}

/// Whether the weapon in hand is the tool a job needs. No weapon (`None` for both) never matches.
pub fn tool_matches(rule: &ToolRule, tool_kind: Option<u32>, tool_id: Option<u32>) -> bool {
    match rule {
        ToolRule::Kind(kind) => tool_kind == Some(*kind),
        ToolRule::Ids(ids) => tool_id.is_some_and(|id| ids.contains(&id)),
    }
}

/// A value from `low` to `high` taken from `seed`; `low` when `high` is not above it. Same finaliser as the spell
/// draws, kept here so the jobs do not depend on the spell module.
fn between(low: i64, high: i64, seed: u64) -> i64 {
    if high <= low {
        return low;
    }
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let span = (high - low + 1) as u64;
    low + (z % span) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_who_does_not_know_the_job_is_refused_even_for_a_level_zero_skill() {
        assert!(!meets_level(0, 0));
        assert_eq!(gather_time_ms(0, 0), None);
        assert_eq!(gather_quantity(0, 0, 7), None);
    }

    #[test]
    fn the_level_must_reach_the_minimum_of_the_skill() {
        assert!(meets_level(10, 10));
        assert!(!meets_level(9, 10));
        assert_eq!(gather_time_ms(9, 10), None);
        assert_eq!(gather_quantity(9, 10, 7), None);
    }

    #[test]
    fn the_time_starts_at_12_seconds_and_drops_100_ms_per_level_above_the_minimum() {
        assert_eq!(gather_time_ms(1, 0), Some(11_900));
        assert_eq!(gather_time_ms(10, 0), Some(11_000));
        assert_eq!(gather_time_ms(30, 10), Some(10_000));
        assert_eq!(gather_time_ms(100, 0), Some(2_000));
        assert_eq!(gather_time_ms(100, 100), Some(12_000));
    }

    #[test]
    fn the_time_never_wraps_when_the_difference_is_out_of_the_usual_range() {
        assert_eq!(gather_time_ms(255, 0), Some(0));
    }

    #[test]
    fn the_quantity_range_widens_by_one_every_five_levels_above_the_minimum() {
        // the bounds of the draw: 1 to 2 + difference / 5
        let bounds = |job, min| {
            let mut lo = i64::MAX;
            let mut hi = i64::MIN;
            for seed in 0..20_000u64 {
                let q = gather_quantity(job, min, seed).unwrap();
                lo = lo.min(q);
                hi = hi.max(q);
            }
            (lo, hi)
        };
        assert_eq!(bounds(1, 1), (1, 2));
        assert_eq!(bounds(4, 0), (1, 2));
        assert_eq!(bounds(5, 0), (1, 3));
        assert_eq!(bounds(9, 0), (1, 3));
        assert_eq!(bounds(10, 0), (1, 4));
        assert_eq!(bounds(100, 0), (1, 22));
    }

    #[test]
    fn the_quantity_draw_is_the_same_for_the_same_seed() {
        assert_eq!(gather_quantity(50, 20, 99), gather_quantity(50, 20, 99));
    }

    #[test]
    fn the_respawn_is_between_6_and_10_seconds_with_both_ends_drawn() {
        let mut lo = u64::MAX;
        let mut hi = 0;
        for seed in 0..20_000u64 {
            let r = respawn_ms(seed);
            assert!((RESPAWN_MIN_MS..=RESPAWN_MAX_MS).contains(&r));
            lo = lo.min(r);
            hi = hi.max(r);
        }
        assert_eq!((lo, hi), (RESPAWN_MIN_MS, RESPAWN_MAX_MS));
    }

    #[test]
    fn a_tool_by_kind_or_by_id() {
        let lumber = ToolRule::Kind(19);
        assert!(tool_matches(&lumber, Some(19), Some(777)));
        assert!(!tool_matches(&lumber, Some(21), Some(777)));
        assert!(!tool_matches(&lumber, None, None));

        let by_id = ToolRule::Ids(vec![1000, 1001]);
        assert!(tool_matches(&by_id, Some(5), Some(1001)));
        assert!(!tool_matches(&by_id, Some(19), Some(999)));
        assert!(!tool_matches(&by_id, None, None));
    }
}
