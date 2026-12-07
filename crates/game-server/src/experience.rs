//! Experience of the characters: the total experience each level needs (`experiencia.txt`, made by
//! the data tool from the game table of the players). Without the file there are no levels to reach:
//! the level stays where it is.

use std::path::Path;

/// Highest level of a character.
pub const MAX_LEVEL: u32 = 200;

/// The total experience a character needs for each level: `xp[0]` is level 1 (zero), `xp[1]` level 2, and so on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Levels {
    xp: Vec<u64>,
}

impl Levels {
    /// Reads `experiencia.txt` of `dir` (an empty table without a directory). Lines are `level:experience`, from level 1
    /// up, without gaps; a bad line is refused with its number.
    pub fn load(dir: Option<&Path>) -> Result<Levels, String> {
        let Some(dir) = dir else {
            return Ok(Levels::default());
        };
        let path = dir.join("experiencia.txt");
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Levels::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Levels, String> {
        let mut xp = Vec::new();
        for (number_of, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("experiencia line {}: {msg}", number_of + 1);
            let (level, value) = line.split_once(':').ok_or_else(|| at("expected level:experience"))?;
            let level: u32 = level.parse().map_err(|_| at("level: not a number"))?;
            let value: u64 = value.parse().map_err(|_| at("experience: not a number"))?;
            if level as usize != xp.len() + 1 {
                return Err(at("levels must come in order from 1"));
            }
            if xp.last().is_some_and(|previous| value < *previous) {
                return Err(at("experience must not go down"));
            }
            xp.push(value);
        }
        Ok(Levels { xp })
    }

    /// The experience a character needs to be at `level` (zero for level 1 or without a table).
    pub fn floor_xp(&self, level: u32) -> u64 {
        let index = (level.max(1) - 1) as usize;
        self.xp.get(index).copied().unwrap_or(0)
    }

    /// The level of a character with `xp` experience: the highest level whose experience it has, at most `MAX_LEVEL`.
    /// Without a table, 1.
    pub fn level_for(&self, xp: u64) -> u32 {
        let reached = self.xp.iter().take(MAX_LEVEL as usize).take_while(|need| **need <= xp).count();
        reached.max(1) as u32
    }

    pub fn is_empty(&self) -> bool {
        self.xp.is_empty()
    }
}

/// Test helper: the real level table, levels 1 to 20 of `experiencia.txt` (spec 41 section 4n).
#[cfg(test)]
pub(crate) fn real_levels_1_to_20() -> Levels {
    Levels::parse(
        "1:0\n2:110\n3:650\n4:1500\n5:2800\n6:4800\n7:7300\n8:10500\n9:14500\n10:19200\n11:25200\n12:32600\n\
         13:41000\n14:50500\n15:61000\n16:75000\n17:91000\n18:115000\n19:142000\n20:171000\n",
    )
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_read_in_order_and_refused_when_out_of_order_or_falling() {
        let levels = Levels::parse("# c\n1:0\n2:100\n3:600\n").unwrap();
        assert_eq!(levels.floor_xp(1), 0);
        assert_eq!(levels.floor_xp(3), 600);
        assert_eq!(levels.floor_xp(9), 0);
        assert!(Levels::parse("1:0\n3:600\n").is_err());
        assert!(Levels::parse("1:0\n2:100\n3:90\n").is_err());
        assert!(Levels::parse("1:x\n").is_err());
    }

    #[test]
    fn the_level_is_the_highest_one_whose_experience_is_reached() {
        let levels = Levels::parse("1:0\n2:100\n3:600\n4:1200\n").unwrap();
        assert_eq!(levels.level_for(0), 1);
        assert_eq!(levels.level_for(99), 1);
        assert_eq!(levels.level_for(100), 2);
        assert_eq!(levels.level_for(1199), 3);
        assert_eq!(levels.level_for(99_999), 4);
        assert_eq!(Levels::default().level_for(99_999), 1);
    }
}
