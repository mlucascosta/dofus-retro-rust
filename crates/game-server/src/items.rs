//! Item models (`itens.txt` in the data folder, outside the repository; the data tool writes
//! it from the game dump). One line per model: `model:type:level:weight:price:positions:effects`. `positions` lists
//! the equipment positions the type can take, separated by `,` (empty: not equipment); `effects` is the base effect text
//! as the dump has it. No name: that text belongs to the client's data pack.

use std::collections::HashMap;
use std::path::Path;

use retro_protocol::map::Equipment;

/// What the server needs of one item model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    /// Type of the item (the number of the items lang).
    pub kind: u32,
    /// Level the character needs to wear it.
    pub level: u32,
    pub weight: u32,
    pub price: u32,
    /// Equipment positions the type can take (see `retro_protocol::inventory::slot`).
    pub positions: Vec<u8>,
    pub effects: String,
    /// Number of the item set the model belongs to (0: none); from the rules file.
    pub set: u32,
    /// A two-handed weapon (it does not go with a shield); from the rules file.
    pub two_handed: bool,
    /// The condition text of wearing it (spec 48 §3); empty: none; from the rules file.
    pub conditions: String,
    /// What a weapon strike reads of the model (spec 50 T228); None for what is not a weapon; from the weapons file.
    pub weapon: Option<WeaponSheet>,
}

/// The weapon part of a model (`armas.txt`): the AP the strike costs, its range, the rate of a critical hit and of a
/// critical failure (a draw of 1 to the rate that equals it), the bonus a critical hit adds to the damage lines, and
/// whether the weapon takes both hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponSheet {
    pub ap: i64,
    pub min_range: i32,
    pub max_range: i32,
    pub critical_rate: i64,
    pub failure_rate: i64,
    pub critical_bonus: i64,
    pub two_handed: bool,
}

/// The type number of the dofus: one of each can be worn.
pub const DOFUS_TYPE: u32 = 23;
/// The type number of the shield.
pub const SHIELD_TYPE: u32 = 82;

/// The item models by number.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ItemTable(HashMap<u32, Model>, crate::sets::ItemSets, crate::forgemagic::Runes);

impl ItemTable {
    /// Reads the text; a bad line is refused with its number. Lines that begin with `#` and empty lines are skipped.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut models = HashMap::new();
        for (n, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("itens.txt line {}: {what}", n + 1);
            let f: Vec<&str> = line.splitn(7, ':').collect();
            if f.len() != 7 {
                return Err(bad("seven fields expected"));
            }
            let num = |s: &str, name: &str| s.parse::<u32>().map_err(|_| bad(&format!("{name} is not a number")));
            let positions =
                if f[5].is_empty() {
                    Vec::new()
                } else {
                    f[5].split(',')
                        .map(|p| p.parse::<u8>().map_err(|_| bad("position is not a number")))
                        .collect::<Result<Vec<u8>, String>>()?
                };
            let model = Model {
                kind: num(f[1], "type")?,
                level: num(f[2], "level")?,
                weight: num(f[3], "weight")?,
                price: num(f[4], "price")?,
                positions,
                effects: f[6].to_owned(),
                set: 0,
                two_handed: false,
                conditions: String::new(),
                weapon: None,
            };
            models.insert(num(f[0], "model")?, model);
        }
        Ok(ItemTable(models, crate::sets::ItemSets::default(), crate::forgemagic::Runes::default()))
    }

    /// The table of the file (and the rules file beside it, when there is one), or an empty one without a path (then no item model is known).
    pub fn load(path: Option<&Path>) -> Result<Self, String> {
        match path {
            None => Ok(ItemTable::default()),
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
                let table = ItemTable::parse(&text)?;
                // the rules file sits next to the table; without it no model has set, two hands or conditions
                let rules = path.with_file_name("itens-regras.txt");
                let table = match std::fs::read_to_string(&rules) {
                    Ok(rules) => table.with_rules(&rules)?,
                    Err(_) => table,
                };
                let table = match std::fs::read_to_string(path.with_file_name("armas.txt")) {
                    Ok(weapons) => table.with_weapons(&weapons)?,
                    Err(_) => table,
                };
                let table = match std::fs::read_to_string(path.with_file_name("conjuntos.txt")) {
                    Ok(sets) => table.with_sets(crate::sets::ItemSets::parse(&sets)?),
                    Err(_) => table,
                };
                match std::fs::read_to_string(path.with_file_name("runas.txt")) {
                    Ok(runes) => table.with_runes(&runes),
                    Err(_) => Ok(table),
                }
            }
        }
    }

    /// Adds the rules file (`itens-regras.txt`, spec 48 §5): `model:set:two-handed:conditions`, one line per model.
    /// A line of a model that is not in the table is skipped.
    pub fn with_rules(mut self, text: &str) -> Result<Self, String> {
        for (n, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("itens-regras.txt line {}: {what}", n + 1);
            let f: Vec<&str> = line.splitn(4, ':').collect();
            if f.len() != 4 {
                return Err(bad("four fields expected"));
            }
            let model: u32 = f[0].parse().map_err(|_| bad("model is not a number"))?;
            let set: u32 = f[1].parse().map_err(|_| bad("set is not a number"))?;
            let two_handed = match f[2] {
                "0" => false,
                "1" => true,
                _ => return Err(bad("two-handed is 0 or 1")),
            };
            if let Some(m) = self.0.get_mut(&model) {
                m.set = set;
                m.two_handed = two_handed;
                m.conditions = f[3].to_owned();
            }
        }
        Ok(self)
    }

    /// Adds the weapons file (`armas.txt`): `model:ap:min range:max range:critical rate:failure rate:critical bonus:
    /// two-handed`, one line per model. A line of a model that is not in the table is skipped.
    pub fn with_weapons(mut self, text: &str) -> Result<Self, String> {
        for (n, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("armas.txt line {}: {what}", n + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 8 {
                return Err(bad("eight fields expected"));
            }
            let num = |i: usize| f[i].parse::<i64>().map_err(|_| bad("not a number"));
            let model: u32 = f[0].parse().map_err(|_| bad("model is not a number"))?;
            let sheet = WeaponSheet {
                ap: num(1)?,
                min_range: i32::try_from(num(2)?).map_err(|_| bad("range too large"))?,
                max_range: i32::try_from(num(3)?).map_err(|_| bad("range too large"))?,
                critical_rate: num(4)?,
                failure_rate: num(5)?,
                critical_bonus: num(6)?,
                two_handed: match f[7] {
                    "0" => false,
                    "1" => true,
                    _ => return Err(bad("two-handed is 0 or 1")),
                },
            };
            if let Some(m) = self.0.get_mut(&model) {
                m.weapon = Some(sheet);
            }
        }
        Ok(self)
    }

    /// Adds the runes (`runas.txt`, spec 48 §8): `model:weight:bonus`; the characteristic of a rune is the first effect of
    /// its model.
    pub fn with_runes(mut self, text: &str) -> Result<Self, String> {
        let runes = crate::forgemagic::Runes::parse(text, |m| self.0.get(&m).map(|x| x.effects.clone()))?;
        self.2 = runes;
        Ok(self)
    }

    pub fn runes(&self) -> &crate::forgemagic::Runes {
        &self.2
    }

    /// Adds the sets (`conjuntos.txt`, spec 48 §4).
    pub fn with_sets(mut self, sets: crate::sets::ItemSets) -> Self {
        self.1 = sets;
        self
    }

    pub fn sets(&self) -> &crate::sets::ItemSets {
        &self.1
    }

    /// Every model with its number, in no fixed order.
    pub fn models(&self) -> impl Iterator<Item = (u32, &Model)> {
        self.0.iter().map(|(n, m)| (*n, m))
    }

    pub fn get(&self, model: u32) -> Option<&Model> {
        self.0.get(&model)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether a character of `level` may wear `model` at `position`: the type takes that position and the level is
    /// enough. An unknown model is never worn.
    pub fn may_wear(&self, model: u32, position: u8, level: u32) -> bool {
        self.get(model).is_some_and(|m| m.positions.contains(&position) && level >= m.level)
    }
}

/// Effect ids of the characteristics a worn item gives (the game's `STATS_ADD_*`, read only).
pub mod effect {
    pub const LIFE: u32 = 110;
    pub const AP: u32 = 111;
    pub const CRITICAL: u32 = 115;
    pub const RANGE: u32 = 117;
    pub const STRENGTH: u32 = 118;
    pub const AGILITY: u32 = 119;
    pub const CHANCE: u32 = 123;
    pub const WISDOM: u32 = 124;
    pub const VITALITY: u32 = 125;
    pub const INTELLIGENCE: u32 = 126;
    pub const MP: u32 = 128;
    pub const INITIATIVE: u32 = 174;
    pub const PROSPECTING: u32 = 176;
}

/// What worn items add to the sheet. The traits are in the order of the `As` groups: strength, vitality, wisdom,
/// chance, agility, intelligence. The range is read but no sheet field carries it yet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bonus {
    pub life: i64,
    pub ap: i64,
    pub mp: i64,
    pub initiative: i64,
    pub prospecting: i64,
    pub range: i64,
    pub traits: [i64; 6],
    /// Every effect of the worn objects by id, for the fight formulas (`formulas::FightStats`).
    pub stats: crate::formulas::FightStats,
    /// What the worn class pieces change in the spells (object effects 281 to 291, see `fight::ClassMod`).
    pub class_mods: Vec<crate::fight::ClassMod>,
    /// The weapon worn (spec 50 T228); None without one.
    pub weapon: Option<crate::fight::Weapon>,
}

impl Bonus {
    /// The characteristic effects of an effects text (`id#a#b#c#d` separated by `,`, numbers in hexadecimal). The value
    /// is the fourth field when it is not zero (a value already fixed), else the second one (the minimum of a roll).
    /// Effects that are not characteristics, and entries that do not read, add nothing.
    pub fn of_effects(text: &str) -> Self {
        let mut bonus = Bonus { stats: crate::formulas::FightStats::of_effects(text), ..Bonus::default() };
        for entry in text.split(',').filter(|e| !e.is_empty()) {
            let fields: Vec<&str> = entry.split('#').collect();
            let Some(id) = fields.first().and_then(|x| u32::from_str_radix(x, 16).ok()) else { continue };
            let field = |i: usize| fields.get(i).and_then(|x| i64::from_str_radix(x, 16).ok());
            let Some(value) = field(3).filter(|v| *v != 0).or_else(|| field(1)) else { continue };
            match id {
                effect::LIFE => bonus.life += value,
                effect::AP => bonus.ap += value,
                effect::MP => bonus.mp += value,
                effect::INITIATIVE => bonus.initiative += value,
                effect::PROSPECTING => bonus.prospecting += value,
                effect::RANGE => bonus.range += value,
                effect::STRENGTH => bonus.traits[0] += value,
                effect::VITALITY => bonus.traits[1] += value,
                effect::WISDOM => bonus.traits[2] += value,
                effect::CHANCE => bonus.traits[3] += value,
                effect::AGILITY => bonus.traits[4] += value,
                effect::INTELLIGENCE => bonus.traits[5] += value,
                _ => {}
            }
        }
        bonus
    }

    /// The spell changes of an effects text: each entry `id#spell#_#value#..` (numbers in hexadecimal) with an id from 281
    /// to 291 is one [`crate::fight::ClassMod`]. Entries that do not read add nothing.
    pub fn class_mods_of(text: &str) -> Vec<crate::fight::ClassMod> {
        text.split(',')
            .filter_map(|entry| {
                let fields: Vec<&str> = entry.split('#').collect();
                let hex = |i: usize| fields.get(i).and_then(|x| i64::from_str_radix(x, 16).ok());
                let effect = u32::try_from(hex(0)?).ok().filter(|e| (281..=291).contains(e))?;
                Some(crate::fight::ClassMod { spell: u32::try_from(hex(1)?).ok()?, effect, value: hex(3)? })
            })
            .collect()
    }

    /// The characteristics of a list of `(effect, value)` pairs (the bonus of a set), by the rule of `of_effects`.
    pub fn of_pairs(pairs: &[(u32, i64)]) -> Self {
        let text: Vec<String> = pairs
            .iter()
            .map(|(effect, value)| {
                let sign = if *value < 0 { "-" } else { "" };
                format!("{effect:x}#{sign}{:x}#0#0", value.unsigned_abs())
            })
            .collect();
        Bonus::of_effects(&text.join(","))
    }

    /// The part of the sheet that `As` shows as equipment.
    pub fn equipment(&self) -> Equipment {
        Equipment {
            ap: self.ap,
            mp: self.mp,
            initiative: self.initiative,
            prospecting: self.prospecting,
            traits: self.traits,
        }
    }
}

impl std::ops::AddAssign for Bonus {
    fn add_assign(&mut self, other: Bonus) {
        self.life += other.life;
        self.ap += other.ap;
        self.mp += other.mp;
        self.initiative += other.initiative;
        self.prospecting += other.prospecting;
        self.range += other.range;
        for (mine, theirs) in self.traits.iter_mut().zip(other.traits) {
            *mine += theirs;
        }
        self.stats += &other.stats;
        for entry in other.class_mods {
            if !self.class_mods.iter().any(|m| m.spell == entry.spell) {
                self.class_mods.push(entry);
            }
        }
        if self.weapon.is_none() {
            self.weapon = other.weapon;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invented models: a hat (type 16, level 1), a sword (type 6, level 3), a potion (type 12, not equipment).
    const SYNTHETIC: &str = "# model:type:level:weight:price:positions:effects\n\
        9001:16:1:2:10:6:1f#0#0#0\n\
        9002:6:3:5:50:1:70#2#0#0#0+1\n\
        9003:12:1:0:3::3b1#0#0#9\n\
        9004:9:1:0:20:2,4:a#1#1#1\n";

    #[test]
    fn lines_become_models_and_comments_and_blank_lines_are_skipped() {
        let t = ItemTable::parse(&format!("\n{SYNTHETIC}")).unwrap();
        assert_eq!(t.len(), 4);
        let sword = t.get(9002).unwrap();
        assert_eq!((sword.kind, sword.level, sword.weight, sword.price), (6, 3, 5, 50));
        assert_eq!(sword.positions, vec![1]);
        assert_eq!(sword.effects, "70#2#0#0#0+1");
        assert!(t.get(9003).unwrap().positions.is_empty());
        assert_eq!(t.get(9004).unwrap().positions, vec![2, 4]);
    }

    #[test]
    fn the_rules_file_adds_set_two_hands_and_conditions() {
        let t = ItemTable::parse(SYNTHETIC)
            .unwrap()
            .with_rules("# comment\n9002:5:1:PL>2&CS>10\n9001:0:0:\n7777:1:0:x\n")
            .unwrap();
        let sword = t.get(9002).unwrap();
        assert_eq!((sword.set, sword.two_handed, sword.conditions.as_str()), (5, true, "PL>2&CS>10"));
        assert_eq!(t.get(9001).unwrap().conditions, "");
        assert!(t.get(7777).is_none(), "a model outside the table is skipped");
        assert!(ItemTable::default().with_rules("9002:5:2:x").is_err());
        assert!(ItemTable::default().with_rules("9002:5").is_err());
    }

    #[test]
    fn the_weapons_file_adds_the_sheet_of_a_weapon() {
        let t = ItemTable::parse(SYNTHETIC)
            .unwrap()
            .with_weapons("# comment\n9002:4:1:2:50:30:5:1\n7777:1:1:1:0:0:0:0\n")
            .unwrap();
        let sheet = t.get(9002).unwrap().weapon.unwrap();
        assert_eq!((sheet.ap, sheet.min_range, sheet.max_range), (4, 1, 2));
        assert_eq!(
            (sheet.critical_rate, sheet.failure_rate, sheet.critical_bonus, sheet.two_handed),
            (50, 30, 5, true)
        );
        assert!(t.get(9001).unwrap().weapon.is_none());
        assert!(t.get(7777).is_none(), "a model outside the table is skipped");
        assert!(ItemTable::default().with_weapons("9002:4:1:2:50:30:5").is_err());
        assert!(ItemTable::default().with_weapons("9002:4:1:2:50:30:5:2").is_err());
        assert!(ItemTable::default().with_weapons("9002:x:1:2:50:30:5:0").is_err());
    }

    #[test]
    fn a_bad_line_is_refused_with_its_number() {
        assert!(ItemTable::parse("9001:16:1:2:10:6").unwrap_err().contains("line 1"));
        assert!(ItemTable::parse("9001:x:1:2:10:6:e").unwrap_err().contains("type"));
        assert!(ItemTable::parse("9001:16:1:2:10:q:e").unwrap_err().contains("position"));
    }

    #[test]
    fn wearing_needs_a_position_of_the_type_and_the_level() {
        let t = ItemTable::parse(SYNTHETIC).unwrap();
        assert!(t.may_wear(9002, 1, 3));
        assert!(!t.may_wear(9002, 1, 2), "level 2 is too low for level 3");
        assert!(!t.may_wear(9002, 6, 10), "a sword is not a hat");
        assert!(!t.may_wear(9003, 1, 10), "a potion is not equipment");
        assert!(t.may_wear(9004, 4, 1) && t.may_wear(9004, 2, 1));
        assert!(!t.may_wear(9999, 1, 10), "unknown model");
    }

    #[test]
    fn without_a_path_the_table_is_empty() {
        assert!(ItemTable::load(None).unwrap().is_empty());
    }
}

#[cfg(test)]
mod bonus_tests {
    use super::*;

    #[test]
    fn characteristic_effects_add_their_value_and_others_add_nothing() {
        let text = format!(
            "{:x}#14#0#0#0,{:x}#3#0#0#0,{:x}#2#0#0#0,{:x}#5#0#0#0,{:x}#7#0#0#0,{:x}#9#0#0#0,{:x}#1#0#0#0,1f#4#0#0#0,zz#1#0#0#0",
            effect::LIFE,
            effect::AP,
            effect::STRENGTH,
            effect::AGILITY,
            effect::PROSPECTING,
            effect::INITIATIVE,
            effect::MP,
        );
        let b = Bonus::of_effects(&text);
        assert_eq!((b.life, b.ap, b.mp), (20, 3, 1));
        assert_eq!((b.initiative, b.prospecting), (9, 7));
        assert_eq!(
            b.traits,
            [2, 0, 0, 0, 5, 0],
            "strength and agility only; the unknown id and the bad entry add nothing"
        );
    }

    #[test]
    fn a_fixed_value_wins_over_the_first_field_and_a_roll_gives_its_minimum() {
        let fixed = format!("{:x}#0#0#6", effect::VITALITY);
        assert_eq!(Bonus::of_effects(&fixed).traits[1], 6);
        let roll = format!("{:x}#a#f#0#1d5+10", effect::VITALITY);
        assert_eq!(Bonus::of_effects(&roll).traits[1], 10);
        assert_eq!(Bonus::of_effects(""), Bonus::default());
    }

    #[test]
    fn bonuses_add_up_over_the_worn_objects() {
        let mut total = Bonus::of_effects(&format!("{:x}#2#0#0#0", effect::LIFE));
        total += Bonus::of_effects(&format!("{:x}#3#0#0#0", effect::LIFE));
        assert_eq!(total.life, 5);
        assert_eq!(total.equipment().traits, [0; 6]);
    }
}
