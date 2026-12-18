//! The conquest of the world: which side holds each conquerable subarea, the balance and the bonus the sides give
//! (spec 41 §28). The server has no subarea table in its pack yet, so the registry starts empty (every share is zero) and
//! the session uses the area of the map as its subarea (a stand-in); a subarea is given with `hold`.

use std::collections::BTreeMap;

/// What the game computes on the world. All the shares are percents.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Conquest {
    /// The conquerable subareas: number to (area, side, map of the prism, 0 without one).
    subareas: BTreeMap<u32, Hold>,
    /// The areas that hold a side: number to (side, has a prism).
    areas: BTreeMap<u32, (u8, bool)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hold {
    area: u32,
    side: u8,
    prism_map: u32,
}

impl Conquest {
    /// Sets the side that holds a subarea of `area` (0 for nobody) and the map of its prism (0 for none).
    pub fn hold(&mut self, subarea: u32, area: u32, side: u8, prism_map: u32) {
        self.subareas.insert(subarea, Hold { area, side, prism_map });
    }

    /// Sets the side that holds a whole area and whether it has a prism.
    pub fn hold_area(&mut self, area: u32, side: u8, prism: bool) {
        self.areas.insert(area, (side, prism));
    }

    /// The side of a subarea, 0 for neutral or unknown.
    pub fn side_of(&self, subarea: u32) -> u8 {
        self.subareas.get(&subarea).map_or(0, |h| h.side)
    }

    /// The map of the prism of a subarea, if it has one.
    pub fn prism_map(&self, subarea: u32) -> Option<u32> {
        self.subareas.get(&subarea).map(|h| h.prism_map).filter(|m| *m != 0)
    }

    /// The maps of the prisms of a side, in the order of the subareas.
    pub fn prisms_of(&self, side: u8) -> Vec<u32> {
        self.subareas.values().filter(|h| h.side == side && h.prism_map != 0).map(|h| h.prism_map).collect()
    }

    /// The share of the world a side holds: the game counts the subareas of the side, ten for each four, rounded to the
    /// nearest whole (the half goes to the even one). A neutral side, or one with no subarea, has zero.
    pub fn balance_world(&self, side: u8) -> i32 {
        if side == 0 {
            return 0;
        }
        let count = self.subareas.values().filter(|h| h.side == side).count() as i32;
        round_even(f64::from(10 * count / 4) / 10.0)
    }

    /// The share of `area` a side holds: its subareas over all the subareas of the area.
    pub fn balance_area(&self, area: u32, side: u8) -> i32 {
        if side == 0 {
            return 0;
        }
        let all = self.subareas.values().filter(|h| h.area == area).count() as i32;
        let mine = self.subareas.values().filter(|h| h.area == area && h.side == side).count() as i32;
        if mine == 0 || all == 0 {
            return 0;
        }
        round_even(f64::from(1000 * mine / all) / 10.0)
    }

    /// The share the grade adds: `grade / 2.5 + 1`, rounded.
    pub fn grade_bonus(grade: u8) -> i32 {
        round_even(f64::from(grade) / 2.5 + 1.0)
    }

    /// The factor the alignment gives to experience, drops and gathering (1 for a neutral character): one plus the world
    /// share times the grade share, over a hundred.
    pub fn factor(&self, side: u8, grade: u8) -> f64 {
        if side == 0 {
            return 1.0;
        }
        let factor = 1.0 + f64::from(self.balance_world(side) * Self::grade_bonus(grade)) / 100.0;
        factor.max(1.0)
    }

    /// The text of `CW`: for the side `side`, `areas held|subareas listed|subareas listed minus the held ones of the whole
    /// world|` and the subareas of the world
    /// (`number,side,0,prism map,1`, a neutral one as -1), then `|areas held|areas|` and the areas that hold a side
    /// (`number,side,1,prism`). The map of a subarea whose area is `area` only, as the game does for the area of the
    /// character; with no area given every subarea is listed.
    pub fn world_text(&self, side: u8, area: Option<u32>) -> String {
        let listed: Vec<(&u32, &Hold)> =
            self.subareas.iter().filter(|(_, h)| area.is_none_or(|a| h.area == a)).collect();
        let subareas: Vec<String> = listed
            .iter()
            .map(|(id, h)| format!("{id},{},0,{},1", if h.side == 0 { -1 } else { i32::from(h.side) }, h.prism_map))
            .collect();
        let held_areas = self.areas.values().filter(|(s, _)| *s == side).count();
        let held_subareas = self.subareas.values().filter(|h| h.side == 1 || h.side == 2).count();
        let areas: Vec<String> = self
            .areas
            .iter()
            .filter(|(_, (s, _))| *s != 0)
            .map(|(id, (s, prism))| format!("{id},{s},1,{}", i32::from(*prism)))
            .collect();
        format!(
            "{held_areas}|{}|{}|{}|{held_areas}|{}|{}",
            listed.len(),
            listed.len() as i64 - held_subareas as i64,
            subareas.join(";"),
            self.areas.len(),
            areas.join(";")
        )
    }
}

/// The nearest whole, the half to the even one (`rint`).
fn round_even(x: f64) -> i32 {
    let floor = x.floor();
    let diff = x - floor;
    let rounded = if (diff - 0.5).abs() < f64::EPSILON {
        if floor % 2.0 == 0.0 {
            floor
        } else {
            floor + 1.0
        }
    } else {
        x.round()
    };
    rounded as i32
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_prisms_of_a_side_are_listed_by_subarea() {
        let mut c = Conquest::default();
        c.hold(5, 1, 1, 500);
        c.hold(2, 1, 1, 200);
        c.hold(3, 1, 1, 0);
        c.hold(4, 1, 2, 400);
        assert_eq!(c.prisms_of(1), vec![200, 500]);
        assert_eq!(c.prisms_of(2), vec![400]);
        assert!(c.prisms_of(0).is_empty());
    }

    use super::*;

    fn world() -> Conquest {
        let mut c = Conquest::default();
        // area 7 has four subareas: two of side 1, one of side 2, one neutral; area 8 has one of side 1
        c.hold(70, 7, 1, 5000);
        c.hold(71, 7, 1, 0);
        c.hold(72, 7, 2, 5002);
        c.hold(73, 7, 0, 0);
        c.hold(80, 8, 1, 0);
        c
    }

    #[test]
    fn an_empty_conquest_gives_zero_everywhere() {
        let c = Conquest::default();
        assert_eq!((c.balance_world(1), c.balance_area(7, 1)), (0, 0));
        assert_eq!(c.factor(1, 5), 1.0);
        assert_eq!(c.world_text(1, None), "0|0|0||0|0|");
    }

    #[test]
    fn the_world_balance_counts_ten_for_four_subareas_and_the_area_balance_the_share() {
        let c = world();
        // 3 subareas of side 1: 30 / 4 = 7 (whole division), 7 / 10 = 0.7, rounds to 1
        assert_eq!(c.balance_world(1), 1);
        assert_eq!(c.balance_world(2), 0, "one subarea: 10 / 4 = 2, 0.2 rounds to 0");
        assert_eq!(c.balance_world(0), 0, "the neutral has no share");
        // area 7: 2 of 4 for side 1 = 50 percent; 1 of 4 for side 2 = 25 percent; area 8: all of it
        assert_eq!(c.balance_area(7, 1), 50);
        assert_eq!(c.balance_area(7, 2), 25);
        assert_eq!(c.balance_area(8, 1), 100);
        assert_eq!(c.balance_area(8, 2), 0);
    }

    #[test]
    fn the_grade_bonus_rounds_half_to_even_and_the_factor_never_drops_below_one() {
        assert_eq!(Conquest::grade_bonus(0), 1);
        assert_eq!(Conquest::grade_bonus(1), 1);
        assert_eq!(Conquest::grade_bonus(3), 2);
        assert_eq!(Conquest::grade_bonus(5), 3);
        assert_eq!(Conquest::grade_bonus(10), 5);
        let c = world();
        assert_eq!(c.factor(0, 10), 1.0);
        assert!((c.factor(1, 10) - 1.05).abs() < 1e-9, "world share 1 times grade bonus 5");
    }

    #[test]
    fn the_prism_map_and_the_side_of_a_subarea_come_from_what_it_holds() {
        let c = world();
        assert_eq!((c.side_of(70), c.side_of(73), c.side_of(999)), (1, 0, 0));
        assert_eq!((c.prism_map(70), c.prism_map(71), c.prism_map(999)), (Some(5000), None, None));
    }

    #[test]
    fn the_world_text_lists_the_subareas_and_the_areas_that_hold_a_side() {
        let mut c = world();
        c.hold_area(7, 1, true);
        c.hold_area(9, 2, false);
        assert_eq!(
            c.world_text(1, Some(7)),
            "1|4|0|70,1,0,5000,1;71,1,0,0,1;72,2,0,5002,1;73,-1,0,0,1|1|2|7,1,1,1;9,2,1,0"
        );
    }
}
