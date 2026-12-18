//! The conquest of the world: which side holds each conquerable subarea, the prisms that stand on the maps, the balance and
//! the bonus the sides give (spec 41 §28 and §35). The subarea table (`subareas.txt`: area, side at the start, whether the
//! subarea can be conquered, neighbours) comes from the dump; without it the registry starts empty (every share is zero)
//! and the session uses the area of the map as its subarea (a stand-in); a subarea is also given with `hold`.

use crate::alignment;
use std::collections::BTreeMap;
use store::prisms::{PrismRow, SideRow};

/// The file of the subareas the importer writes: `subarea:area:conquerable:side:neighbours`.
pub const SUBAREAS: &str = "subareas.txt";

/// How long a new prism cannot be attacked (an hour), in seconds of the server clock.
pub const NEW_SECONDS: u64 = 3600;

/// The number of the first prism; each next one is three below the lowest (`-105`, `-108`, ...).
const FIRST_NUMBER: i32 = -105;

/// The graphic of the prism of each side, and the number of its name.
const GRAPHIC: [u32; 2] = [8101, 8100];
const NAME: [u32; 2] = [1111, 1112];

/// The area and the subareas where a prism cannot be put (spec 41 §35).
const NO_PRISM_AREA: u32 = 42;
/// How long a subarea stays neutral after its prism fell (five minutes), before it can be taken again.
pub const NEUTRAL_SECONDS: u64 = 300;
const NO_PRISM_SUBAREAS: [u32; 2] = [9, 95];

/// The state of a prism: new (just set, cannot be attacked), normal (can be attacked) or in a fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrismState {
    New,
    Normal,
    Fighting,
}

/// A prism standing on a map, holding its subarea for its side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prism {
    /// Negative, as the game numbers them.
    pub id: i32,
    pub side: u8,
    pub level: u32,
    pub map: u32,
    pub cell: u32,
    /// The honor of who set it: it gives the grade the prism shows.
    pub honor: u32,
    pub subarea: u32,
    /// The area the prism took when it was set (-1 when the area already had a side).
    pub area: i32,
    /// The second (server clock) it was set at.
    pub placed_at: u64,
    /// In a fight (the prism fight is not ported, so nothing sets it yet).
    pub fighting: bool,
}

impl Prism {
    /// New for the first hour after it was set, then normal; a prism in a fight is in a fight.
    pub fn state(&self, now: u64) -> PrismState {
        if self.fighting {
            PrismState::Fighting
        } else if now.saturating_sub(self.placed_at) < NEW_SECONDS {
            PrismState::New
        } else {
            PrismState::Normal
        }
    }

    /// Whether it can be attacked now: normal, and not in a fight.
    pub fn vulnerable(&self, now: u64) -> bool {
        self.state(now) == PrismState::Normal
    }

    /// The grade it shows: the grade its honor gives to its side.
    pub fn grade(&self) -> u8 {
        alignment::grade_of(self.side, self.honor)
    }

    /// The map actor of the prism (`GM` item): cell, orientation, bonus, number, name, kind -10, the sprite, the level,
    /// the grade and the side. None while it is in a fight (the game does not show it then).
    pub fn actor(&self) -> Option<retro_protocol::map::Actor> {
        if self.fighting {
            return None;
        }
        let at = usize::from(self.side != 1);
        Some(retro_protocol::map::Actor {
            fields: vec![
                self.cell.to_string(),
                "1".into(),
                "0".into(),
                self.id.to_string(),
                NAME[at].to_string(),
                "-10".into(),
                format!("{}^100", GRAPHIC[at]),
                self.level.to_string(),
                self.grade().to_string(),
                self.side.to_string(),
            ],
        })
    }
}

/// Why a prism is not put by `Conquest::place`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceRefusal {
    /// The subarea is not in the table, or the area or subarea does not take prisms (`Im1146`).
    Forbidden,
    /// The subarea already has a side, or it cannot be conquered (`Im1149`).
    Held,
}

/// What the game computes on the world. All the shares are percents.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Conquest {
    /// The conquerable subareas: number to what holds them.
    subareas: BTreeMap<u32, Hold>,
    /// The areas that hold a side: number to (side, has a prism).
    areas: BTreeMap<u32, (u8, bool)>,
    /// The prisms by number.
    prisms: BTreeMap<i32, Prism>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Hold {
    area: u32,
    side: u8,
    /// The number of the prism that stands in it.
    prism: Option<i32>,
    conquerable: bool,
    /// The second before which a taken subarea stays neutral and cannot be taken (0 for no wait).
    neutral_until: u64,
    near: Vec<u32>,
}

impl Conquest {
    /// Sets the side that holds a subarea of `area` (0 for nobody) and the map of its prism (0 for none). A prism is made
    /// for the map with the next number (level 1, cell 0, new at second 0); the subarea can be conquered.
    pub fn hold(&mut self, subarea: u32, area: u32, side: u8, prism_map: u32) {
        if let Some(old) = self.subareas.get(&subarea).and_then(|h| h.prism) {
            self.prisms.remove(&old);
        }
        let prism = (prism_map != 0).then(|| {
            let id = self.next_number();
            let prism = Prism {
                id,
                side,
                level: 1,
                map: prism_map,
                cell: 0,
                honor: 0,
                subarea,
                area: -1,
                placed_at: 0,
                fighting: false,
            };
            self.prisms.insert(id, prism);
            id
        });
        let near = self.subareas.get(&subarea).map(|h| h.near.clone()).unwrap_or_default();
        self.subareas.insert(subarea, Hold { area, side, prism, conquerable: true, neutral_until: 0, near });
    }

    /// Sets the side that holds a whole area and whether it has a prism.
    pub fn hold_area(&mut self, area: u32, side: u8, prism: bool) {
        self.areas.insert(area, (side, prism));
    }

    /// Reads the subarea table: one `subarea:area:conquerable:side:neighbours` line per subarea (neighbours comma
    /// separated, empty for none). A line that does not read refuses the text.
    pub fn load_subareas(&mut self, text: &str) -> Result<(), String> {
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = || format!("line {}: not `subarea:area:conquerable:side:neighbours`", n + 1);
            let parts: Vec<&str> = line.split(':').collect();
            let [subarea, area, conquerable, side, near] = parts[..] else { return Err(bad()) };
            let near: Option<Vec<u32>> =
                near.split(',').filter(|v| !v.is_empty()).map(|v| v.parse().ok()).collect::<Option<_>>();
            let (Ok(subarea), Ok(area), Ok(conquerable), Ok(side), Some(near)) =
                (subarea.parse(), area.parse(), conquerable.parse::<u8>(), side.parse(), near)
            else {
                return Err(bad());
            };
            self.subareas.entry(subarea).or_insert(Hold {
                area,
                side,
                prism: None,
                conquerable: conquerable != 0,
                neutral_until: 0,
                near,
            });
        }
        Ok(())
    }

    /// Reads the subareas file of the folder; without a folder or a file the table is empty.
    pub fn load(&mut self, dir: Option<&std::path::Path>) -> Result<(), String> {
        let Some(path) = dir.map(|d| d.join(SUBAREAS)).filter(|p| p.exists()) else {
            return Ok(());
        };
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.load_subareas(&text).map_err(|e| format!("{SUBAREAS}: {e}"))
    }

    /// The number the next prism takes: three below the lowest one so far.
    fn next_number(&self) -> i32 {
        self.prisms.keys().next().map_or(FIRST_NUMBER, |lowest| (*lowest).min(FIRST_NUMBER + 3) - 3)
    }

    /// The side of a subarea, 0 for neutral or unknown.
    pub fn side_of(&self, subarea: u32) -> u8 {
        self.subareas.get(&subarea).map_or(0, |h| h.side)
    }

    /// The area a subarea belongs to, when the table has it.
    pub fn area_of(&self, subarea: u32) -> Option<u32> {
        self.subareas.get(&subarea).map(|h| h.area)
    }

    /// Whether a subarea is in the table and can be conquered.
    pub fn conquerable(&self, subarea: u32) -> bool {
        self.subareas.get(&subarea).is_some_and(|h| h.conquerable)
    }

    /// Whether one of the neighbours of a subarea is held by `side` (a prism goes only next to what the side holds).
    pub fn owns_near(&self, subarea: u32, side: u8) -> bool {
        self.subareas.get(&subarea).is_some_and(|h| h.near.iter().any(|n| self.side_of(*n) == side))
    }

    /// The prism of a subarea, if it has one.
    pub fn prism_of(&self, subarea: u32) -> Option<&Prism> {
        self.subareas.get(&subarea).and_then(|h| h.prism).and_then(|id| self.prisms.get(&id))
    }

    /// The prism of a number.
    pub fn prism(&self, id: i32) -> Option<&Prism> {
        self.prisms.get(&id)
    }

    /// The prism standing on a map.
    pub fn prism_on(&self, map: u32) -> Option<&Prism> {
        self.prisms.values().find(|p| p.map == map)
    }

    /// Puts a prism of `side` on `map` (`cell`) in `subarea`, set by someone with `honor`, at the second `now`: the
    /// subarea takes the side, and the area too when it had none. Refused when the subarea is not in the table or is one
    /// where prisms are not allowed, or when it has a side already or cannot be conquered.
    pub fn place(
        &mut self,
        subarea: u32,
        side: u8,
        (map, cell): (u32, u32),
        honor: u32,
        now: u64,
    ) -> Result<Prism, PlaceRefusal> {
        let Some(hold) = self.subareas.get(&subarea) else { return Err(PlaceRefusal::Forbidden) };
        if hold.area == NO_PRISM_AREA || NO_PRISM_SUBAREAS.contains(&subarea) {
            return Err(PlaceRefusal::Forbidden);
        }
        if hold.side != 0 || !hold.conquerable || now < hold.neutral_until {
            return Err(PlaceRefusal::Held);
        }
        let area = hold.area;
        let id = self.next_number();
        let takes_area = self.areas.get(&area).is_none_or(|(s, _)| *s == 0);
        let prism = Prism {
            id,
            side,
            level: 1,
            map,
            cell,
            honor,
            subarea,
            area: if takes_area { i32::try_from(area).unwrap_or(-1) } else { -1 },
            placed_at: now,
            fighting: false,
        };
        if takes_area {
            self.areas.insert(area, (side, true));
        }
        if let Some(hold) = self.subareas.get_mut(&subarea) {
            hold.side = side;
            hold.prism = Some(id);
        }
        self.prisms.insert(id, prism.clone());
        Ok(prism)
    }

    /// Takes a prism out at the second `now`: its subarea goes back to nobody and stays neutral for `NEUTRAL_SECONDS`
    /// (nobody can put a prism in it before), and so does the area the prism took.
    pub fn remove(&mut self, id: i32, now: u64) -> Option<Prism> {
        let prism = self.prisms.remove(&id)?;
        if let Some(hold) = self.subareas.get_mut(&prism.subarea) {
            hold.side = 0;
            hold.prism = None;
            hold.neutral_until = now + NEUTRAL_SECONDS;
        }
        if let Ok(area) = u32::try_from(prism.area) {
            self.areas.insert(area, (0, false));
        }
        Some(prism)
    }

    /// Whether a subarea is in its neutral wait at the second `now` (a prism fell in it a short while ago).
    pub fn is_waiting(&self, subarea: u32, now: u64) -> bool {
        self.subareas.get(&subarea).is_some_and(|h| now < h.neutral_until)
    }

    /// Marks a prism as in a fight or not.
    pub fn set_fighting(&mut self, id: i32, fighting: bool) {
        if let Some(prism) = self.prisms.get_mut(&id) {
            prism.fighting = fighting;
        }
    }

    /// What `CIJ` answers for a subarea: `-3` without a prism, `-2` in a fight, `-1` standing.
    pub fn state_text(&self, subarea: u32) -> &'static str {
        match self.prism_of(subarea) {
            None => "-3",
            Some(p) if p.fighting => "-2",
            Some(_) => "-1",
        }
    }

    /// The map of the prism of a subarea, if it has one.
    pub fn prism_map(&self, subarea: u32) -> Option<u32> {
        self.prism_of(subarea).map(|p| p.map)
    }

    /// The prisms of a side, in the order of the subareas.
    pub fn prisms_of_side(&self, side: u8) -> Vec<&Prism> {
        self.subareas
            .values()
            .filter(|h| h.side == side)
            .filter_map(|h| h.prism.and_then(|id| self.prisms.get(&id)))
            .collect()
    }

    /// The maps of the prisms of a side, in the order of the subareas.
    pub fn prisms_of(&self, side: u8) -> Vec<u32> {
        self.prisms_of_side(side).into_iter().map(|p| p.map).collect()
    }

    /// The prisms and the sides for the store: every prism, and the side of every subarea and area that has a side or
    /// has a row in the table.
    pub fn rows(&self) -> (Vec<PrismRow>, Vec<SideRow>) {
        let prisms = self
            .prisms
            .values()
            .map(|p| PrismRow {
                id: p.id,
                side: p.side,
                level: p.level,
                map: p.map,
                cell: p.cell,
                honor: p.honor,
                subarea: p.subarea,
                area: p.area,
                placed_at: p.placed_at,
            })
            .collect();
        let mut sides: Vec<SideRow> =
            self.subareas.iter().map(|(n, h)| SideRow { area: false, number: *n, side: h.side }).collect();
        sides.extend(self.areas.iter().map(|(n, (s, _))| SideRow { area: true, number: *n, side: *s }));
        (prisms, sides)
    }

    /// Puts back what the store kept over the table of the dump: the sides of the subareas and areas it knew, then the
    /// prisms (a prism whose subarea is not known is left out).
    pub fn with_rows(mut self, prisms: &[PrismRow], sides: &[SideRow]) -> Self {
        for row in sides {
            if row.area {
                let has_prism = prisms.iter().any(|p| p.area == i32::try_from(row.number).unwrap_or(-1));
                self.areas.insert(row.number, (row.side, has_prism));
            } else if let Some(hold) = self.subareas.get_mut(&row.number) {
                hold.side = row.side;
            }
        }
        for row in prisms {
            let Some(hold) = self.subareas.get_mut(&row.subarea) else { continue };
            hold.prism = Some(row.id);
            self.prisms.insert(
                row.id,
                Prism {
                    id: row.id,
                    side: row.side,
                    level: row.level,
                    map: row.map,
                    cell: row.cell,
                    honor: row.honor,
                    subarea: row.subarea,
                    area: row.area,
                    placed_at: row.placed_at,
                    fighting: false,
                },
            );
        }
        self
    }

    /// The share of the world a side holds: the game counts the subareas of the side, ten for each four, rounded to the
    /// nearest whole (the half goes to the even one). A neutral side, or one with no subarea, has zero.
    pub fn balance_world(&self, side: u8) -> i32 {
        if side == 0 {
            return 0;
        }
        let count = self.subareas.values().filter(|h| h.conquerable && h.side == side).count() as i32;
        round_even(f64::from(10 * count / 4) / 10.0)
    }

    /// The share of `area` a side holds: its subareas over all the subareas of the area.
    pub fn balance_area(&self, area: u32, side: u8) -> i32 {
        if side == 0 {
            return 0;
        }
        let all = self.subareas.values().filter(|h| h.conquerable && h.area == area).count() as i32;
        let mine = self.subareas.values().filter(|h| h.conquerable && h.area == area && h.side == side).count() as i32;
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
            self.subareas.iter().filter(|(_, h)| h.conquerable && area.is_none_or(|a| h.area == a)).collect();
        let subareas: Vec<String> = listed
            .iter()
            .map(|(id, h)| {
                let map = h.prism.and_then(|p| self.prisms.get(&p)).map_or(0, |p| p.map);
                format!("{id},{},0,{map},1", if h.side == 0 { -1 } else { i32::from(h.side) })
            })
            .collect();
        let held_areas = self.areas.values().filter(|(s, _)| *s == side).count();
        let held_subareas = self.subareas.values().filter(|h| h.conquerable && (h.side == 1 || h.side == 2)).count();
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
