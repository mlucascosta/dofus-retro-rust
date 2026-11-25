//! Spell tables: the tables the game server reads from outside the repository (`--spells DIR`). The generator of the
//! dump (`ferramentas/servidor/the table tool`, outside the repository) writes them in that folder:
//!
//! - `feiticos.txt`, one line per spell and level: `spell:level:AP:min-range:max-range:LOS(1/0):effects`, where
//!   `effects` is `effect,min,max|...` (or `-`). The damage effects are [`DAMAGE_EFFECTS`]: neutral and the four
//!   elements, direct damage. Other effects are read and kept, not applied yet.
//! - `feiticos-classe.txt`, the starting spells of each class: `breed:spell:level:place`, the place on the bar (1 to 30,
//!   the first ones in the class file are the first places). A character knows them when it enters the game.
//!
//! Lines starting with `#` and empty lines are skipped; any other line that does not read is refused with its number.
//! The damage of a spell is drawn between its minimum and maximum with a seed that the caller gives (deterministic, so
//! the tests and the fight agree; the drawing is ours, not the reference server's).

use std::collections::HashMap;
use std::path::Path;

/// Direct damage effects: neutral (100) and water, earth, air, fire (96 to 99).
pub const DAMAGE_EFFECTS: [u32; 5] = [96, 97, 98, 99, 100];
/// Life steal effects, in the order of [`DAMAGE_EFFECTS`] (91 water, 92 earth, 93 air, 94 fire, 95 neutral): the target
/// loses the damage and the caster heals half of it.
pub const STEAL_EFFECTS: [u32; 5] = [91, 92, 93, 94, 95];
/// Heal effect: gives life to an ally of the caster (or to the caster) in range.
pub const HEAL_EFFECT: u32 = 108;
/// AP removal from an enemy (101), AP steal (84) and MP steal (77): the points the dodges do not keep (see fight.rs).
pub const AP_REMOVAL: u32 = 101;
pub const AP_STEAL: u32 = 84;
pub const MP_STEAL: u32 = 77;
/// Teleport of the caster to the spell's cell (4), push of the target away from the caster (5, the distance is the first
/// value of the effect) and pull of the target towards the caster (6, the same distance; sent as 5 by the reference).
pub const TELEPORT_EFFECT: u32 = 4;
pub const PUSH_EFFECT: u32 = 5;
pub const PULL_EFFECT: u32 = 6;

/// One effect of a spell level: its id and the two values of its range (the reference server's first two values).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effect {
    pub id: u32,
    pub min: i64,
    pub max: i64,
}

/// One level of a spell: its AP cost, its range, whether it needs a line of sight, and its effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellLevel {
    pub ap: i64,
    pub min_range: i32,
    pub max_range: i32,
    pub line_of_sight: bool,
    pub effects: Vec<Effect>,
}

impl SpellLevel {
    /// The first direct damage effect of the level, if it has one.
    pub fn damage(&self) -> Option<Effect> {
        self.effects.iter().copied().find(|e| DAMAGE_EFFECTS.contains(&e.id))
    }
}

/// The spell levels, by spell and level.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpellTable {
    levels: HashMap<(u32, u8), SpellLevel>,
}

/// A starting spell of a class: the spell, its level when the character starts, and its place on the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Starting {
    pub spell: u32,
    pub level: u8,
    pub place: u8,
}

/// The starting spells by breed (the class number, 1 to 12).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClassSpells {
    by_breed: HashMap<u16, Vec<Starting>>,
}

/// Both tables, as the server holds them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spells {
    pub table: SpellTable,
    pub classes: ClassSpells,
}

impl SpellTable {
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    pub fn len(&self) -> usize {
        self.levels.len()
    }

    pub fn level(&self, spell: u32, level: u8) -> Option<&SpellLevel> {
        self.levels.get(&(spell, level))
    }

    /// Reads the text of `feiticos.txt`.
    pub fn parse(text: &str) -> Result<SpellTable, String> {
        let mut table = SpellTable::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |what: &str| format!("feiticos.txt line {}: {what}", number + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 7 {
                return Err(at("expected 7 fields"));
            }
            let spell: u32 = f[0].parse().map_err(|_| at("spell is not a number"))?;
            let level: u8 = f[1].parse().map_err(|_| at("level is not a number"))?;
            if !(1..=6).contains(&level) {
                return Err(at("level is not 1 to 6"));
            }
            let ap: i64 = f[2].parse().map_err(|_| at("AP is not a number"))?;
            let min_range: i32 = f[3].parse().map_err(|_| at("minimum range is not a number"))?;
            let max_range: i32 = f[4].parse().map_err(|_| at("maximum range is not a number"))?;
            let line_of_sight = match f[5] {
                "1" => true,
                "0" => false,
                _ => return Err(at("line of sight is not 1 or 0")),
            };
            let mut effects = Vec::new();
            if f[6] != "-" {
                for e in f[6].split('|') {
                    let p: Vec<&str> = e.split(',').collect();
                    let [id, min, max] = p[..] else { return Err(at("effect is not id,min,max")) };
                    effects.push(Effect {
                        id: id.parse().map_err(|_| at("effect id is not a number"))?,
                        min: min.parse().map_err(|_| at("effect minimum is not a number"))?,
                        max: max.parse().map_err(|_| at("effect maximum is not a number"))?,
                    });
                }
            }
            table.levels.insert((spell, level), SpellLevel { ap, min_range, max_range, line_of_sight, effects });
        }
        Ok(table)
    }
}

impl ClassSpells {
    /// Reads the text of `feiticos-classe.txt`.
    pub fn parse(text: &str) -> Result<ClassSpells, String> {
        let mut classes = ClassSpells::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |what: &str| format!("feiticos-classe.txt line {}: {what}", number + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 4 {
                return Err(at("expected 4 fields"));
            }
            let breed: u16 = f[0].parse().map_err(|_| at("breed is not a number"))?;
            let spell: u32 = f[1].parse().map_err(|_| at("spell is not a number"))?;
            let level: u8 = f[2].parse().map_err(|_| at("level is not a number"))?;
            let place: u8 = f[3].parse().map_err(|_| at("place is not a number"))?;
            if !(1..=30).contains(&place) {
                return Err(at("place is not 1 to 30"));
            }
            classes.by_breed.entry(breed).or_default().push(Starting { spell, level, place });
        }
        Ok(classes)
    }

    /// The starting spells of a breed (empty for an unknown breed).
    pub fn of(&self, breed: u16) -> &[Starting] {
        self.by_breed.get(&breed).map_or(&[], Vec::as_slice)
    }
}

/// Reads the two tables from `dir` (`feiticos.txt` and `feiticos-classe.txt`). Without a folder, both are empty: the
/// fight then uses its own values (`--spells` is optional).
pub fn load(dir: Option<&Path>) -> Result<Spells, String> {
    let Some(dir) = dir else { return Ok(Spells::default()) };
    let read = |name: &str| {
        let path = dir.join(name);
        std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    Ok(Spells {
        table: SpellTable::parse(&read("feiticos.txt")?)?,
        classes: ClassSpells::parse(&read("feiticos-classe.txt")?)?,
    })
}

/// The value of an effect drawn between its minimum and maximum with `seed` (deterministic: the same seed gives the
/// same value). A minimum above the maximum gives the minimum.
pub fn draw(effect: Effect, seed: u64) -> i64 {
    if effect.max <= effect.min {
        return effect.min;
    }
    // splitmix64 finaliser: spreads the seed over the range
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let span = (effect.max - effect.min + 1) as u64;
    effect.min + (z % span) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "# comment\n\
        1:1:4:1:1:1:100,2,6\n\
        1:2:4:1:1:1:100,3,8|107,1,1\n\
        2:1:3:0:0:0:-\n";

    #[test]
    fn a_level_reads_its_cost_range_line_of_sight_and_effects() {
        let t = SpellTable::parse(TABLE).unwrap();
        assert_eq!(t.len(), 3);
        let l = t.level(1, 2).unwrap();
        assert_eq!((l.ap, l.min_range, l.max_range, l.line_of_sight), (4, 1, 1, true));
        assert_eq!(l.damage(), Some(Effect { id: 100, min: 3, max: 8 }));
        let none = t.level(2, 1).unwrap();
        assert!(!none.line_of_sight && none.effects.is_empty() && none.damage().is_none());
        assert!(t.level(1, 3).is_none());
    }

    #[test]
    fn a_bad_line_is_refused_with_its_number() {
        assert!(SpellTable::parse("1:7:4:1:1:1:-").unwrap_err().contains("line 1"));
        assert!(SpellTable::parse("\n1:1:4:1:1:2:-").unwrap_err().contains("line 2"));
        assert!(SpellTable::parse("1:1:4:1:1:1:100,2").is_err());
    }

    #[test]
    fn classes_read_their_starting_spells_by_breed() {
        let c = ClassSpells::parse("# c\n1:3:1:1\n1:6:1:2\n2:34:1:1\n").unwrap();
        assert_eq!(c.of(1), &[Starting { spell: 3, level: 1, place: 1 }, Starting { spell: 6, level: 1, place: 2 }]);
        assert!(c.of(9).is_empty());
        assert!(ClassSpells::parse("1:3:1:31").is_err());
    }

    #[test]
    fn a_draw_stays_between_the_bounds_and_is_the_same_for_the_same_seed() {
        let e = Effect { id: 100, min: 3, max: 8 };
        let values: Vec<i64> = (0..200).map(|s| draw(e, s)).collect();
        assert!(values.iter().all(|v| (3..=8).contains(v)));
        assert!(values.contains(&3) && values.contains(&8));
        assert_eq!(draw(e, 42), draw(e, 42));
        assert_eq!(draw(Effect { id: 100, min: 5, max: 5 }, 9), 5);
    }

    #[test]
    fn no_folder_gives_empty_tables() {
        let s = load(None).unwrap();
        assert!(s.table.is_empty() && s.classes.of(1).is_empty());
    }
}
