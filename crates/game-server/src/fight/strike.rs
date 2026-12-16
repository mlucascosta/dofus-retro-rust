//! The weapon strike (`GA303`, spec 50 T228): the character strikes a cell with the weapon it wears, or with its fist
//! (spell 0) when it wears none. A strike costs the weapon's AP, reaches the weapon's range (no line of sight is needed),
//! may fail (the critical failure: the strike does nothing and the turn ends) or be critical, and applies the damage
//! lines of the weapon to the first fighter on the cell. The damage goes through the formulas of a spell with one more
//! factor: the weapon mastery and the class that wields that weapon.

use super::*;

/// The weapon a character wears, as a strike reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weapon {
    /// The type of the item (sword, bow, hammer...).
    pub kind: u32,
    pub ap: i64,
    pub min_range: i32,
    pub max_range: i32,
    /// The rate of a critical hit and of a critical failure: a draw of 1 to the rate that equals it (below 2 never).
    pub critical_rate: i64,
    pub failure_rate: i64,
    /// What a critical hit adds to the minimum and the maximum of each damage line.
    pub critical_bonus: i64,
    /// The damage, steal and heal lines of the weapon (effects 91 to 101 and 108), with their dice.
    pub effects: Vec<Effect>,
}

impl Weapon {
    /// The weapon of a worn object: the sheet of its model and the damage lines of its own effect text.
    pub fn of_item(kind: u32, sheet: &crate::items::WeaponSheet, effects: &str) -> Weapon {
        Weapon {
            kind,
            ap: sheet.ap,
            min_range: sheet.min_range,
            max_range: sheet.max_range,
            critical_rate: sheet.critical_rate,
            failure_rate: sheet.failure_rate,
            critical_bonus: sheet.critical_bonus,
            effects: effects.split(',').filter_map(damage_line).collect(),
        }
    }
}

/// The effects a weapon strike applies (the game's list: the steals, the damage, the AP removal and the heal).
const WEAPON_EFFECTS: [u32; 12] = [91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 108];

/// The AP removal (101) is not raised by a critical hit.
const NO_CRITICAL_BONUS: u32 = 101;

/// One damage line of an effect text (`id#min#max#_#dice`, numbers in hexadecimal); None for any other entry.
fn damage_line(entry: &str) -> Option<Effect> {
    let f: Vec<&str> = entry.split('#').collect();
    let id = u32::from_str_radix(f.first()?, 16).ok().filter(|id| WEAPON_EFFECTS.contains(id))?;
    let hex = |i: usize| f.get(i).and_then(|x| i64::from_str_radix(x, 16).ok()).unwrap_or(0);
    let mut line = Effect::new(id, hex(1), hex(2));
    line.dice = f.get(4).and_then(|d| spells::Dice::parse(d)).or_else(|| range_dice(line.min, line.max));
    Some(line)
}

/// The dice that draw from `min` to `max`: `1d(max - min + 1)+(min - 1)`.
fn range_dice(min: i64, max: i64) -> Option<spells::Dice> {
    Some(spells::Dice { count: 1, faces: (max - min + 1).max(1), add: min - 1 })
}

/// The factor, in percent, of the class `class` with a weapon of type `kind` (the game's table: the two weapons a class
/// wields best, 100 and 95; any other weapon, and any other class, 90).
fn class_factor(class: i32, kind: u32) -> i64 {
    const SWORD: u32 = 6;
    const HAMMER: u32 = 7;
    const STAFF: u32 = 4;
    const WAND: u32 = 3;
    const DAGGER: u32 = 5;
    const BOW: u32 = 2;
    const SHOVEL: u32 = 8;
    const AXE: u32 = 19;
    // (the class, the weapon at 100, the weapon at 95)
    let (best, good) = match class {
        1 | 10 => (STAFF, WAND),
        2 => (HAMMER, STAFF),
        3 => (SHOVEL, HAMMER),
        4 => (DAGGER, BOW),
        5 => (HAMMER, WAND),
        6 => (SWORD, DAGGER),
        7 => (WAND, STAFF),
        8 => (SWORD, HAMMER),
        9 => (BOW, DAGGER),
        12 => (AXE, STAFF),
        _ => return 90,
    };
    match kind {
        k if k == best => 100,
        k if k == good => 95,
        _ => 90,
    }
}

/// The spells whose buffs carry the mastery of a type of weapon (the game keeps the mastery of the bow, staff, sword,
/// hammer, wand, dagger, shovel and axe as buffs of these spells).
fn mastery_spell(kind: u32) -> Option<u32> {
    match kind {
        2 => Some(392),
        4 => Some(390),
        6 => Some(391),
        7 => Some(393),
        3 => Some(394),
        5 => Some(395),
        8 => Some(396),
        19 => Some(397),
        _ => None,
    }
}

impl Fight {
    /// `GA303<cell>` of the character in its turn (see the module). Without a weapon it casts the fist, the spell 0 of
    /// `table`. With one, in the game's order: the AP (`Im1170`), the range (`Im1171`), the critical failure (`GA;305`, the
    /// turn ends), then `GA;303` with the cell, `GA;301` for a critical hit, the lines of the weapon on the first fighter of
    /// the cell, and the AP spent (`GA;102`).
    pub fn strike(&mut self, hero: i64, grid: &Grid, cell: i32, table: &SpellTable) -> Vec<ServerMessage> {
        if !self.is_my_turn(hero) {
            return refused();
        }
        let Some(weapon) = self.weapons.get(&hero).cloned() else {
            return self.cast(hero, grid, 0, cell, table, &[Starting { spell: 0, level: 1, place: 0 }]);
        };
        let my_ap = self.fighters.iter().find(|f| f.id == hero).map_or(0, |f| f.ap);
        if my_ap < weapon.ap {
            return refusal(hero, Some(("1170", format!("{my_ap}~{}", weapon.ap))));
        }
        if grid.cell(cell).is_none() {
            return refusal(hero, Some(("1172", String::new())));
        }
        let distance = grid.distance(self.cell_of(hero), cell);
        if !(weapon.min_range..=weapon.max_range).contains(&distance) {
            return refusal(hero, Some(("1171", format!("{}~{}~{distance}", weapon.min_range, weapon.max_range))));
        }
        let n = self.next_action();
        let seed = (303u64 << 32) ^ (cell as u64) << 16 ^ u64::from(n);
        if one_in(seed ^ FAILURE_SALT, weapon.failure_rate) {
            let mut out = vec![
                ServerMessage::ActionStarted(hero),
                game(Some(n), FightAction::WeaponFumble { caster: hero }),
                ServerMessage::ActionFinishedBy { n: i64::from(n), id: hero },
            ];
            out.extend(self.pass(hero, grid, table));
            return out;
        }
        let critical = self.weapon_critical(hero, &weapon, seed);
        let mut out = vec![
            ServerMessage::ActionStarted(hero),
            game(Some(n), FightAction::WeaponStrike { caster: hero, cell: CellId(cell as u16) }),
        ];
        if critical {
            out.push(game(Some(n), FightAction::WeaponCritical { caster: hero }));
        }
        let level = weapon_level(&weapon, critical);
        out.extend(self.cast_reveal(hero, 0, n));
        self.strike_scale = self.weapon_scale(hero, &weapon);
        out.extend(self.apply_spell(grid, hero, cell, 0, &level, seed, n));
        self.strike_scale = 10_000;
        if let Some(f) = self.fighter_mut(hero) {
            f.ap -= weapon.ap;
        }
        out.push(game(Some(n), FightAction::Ap { target: hero, delta: -weapon.ap }));
        out.push(self.states());
        out.push(ServerMessage::ActionFinishedBy { n: i64::from(n), id: hero });
        out
    }

    /// Whether a strike is critical (the game's rule): a rate below 2 never is; the rate less the character's critical
    /// bonus, divided by the agility's factor ([`formulas::critical_rate`]), then one draw of 1 to that rate.
    fn weapon_critical(&self, hero: i64, weapon: &Weapon, seed: u64) -> bool {
        if weapon.critical_rate < 2 {
            return false;
        }
        let stats = self.total_stats(hero);
        let rate = formulas::critical_rate(
            weapon.critical_rate - stats.effect(crate::items::effect::CRITICAL),
            stats.effect(crate::items::effect::AGILITY),
        );
        one_in(seed ^ CRITICAL_SALT, rate)
    }

    /// The factor of the strike on the roll of its damage, in ten thousandths: the mastery of the weapon type (the sum of
    /// the values of the buffs of its mastery spell, in percent) times the class factor with that weapon (in percent).
    fn weapon_scale(&self, hero: i64, weapon: &Weapon) -> i64 {
        let class = self.hero_lines.get(&hero).map_or(0, |l| l.class);
        let mastery: i64 = mastery_spell(weapon.kind).map_or(0, |spell| {
            self.fighters
                .iter()
                .find(|f| f.id == hero)
                .map_or(0, |f| f.buffs.iter().filter(|b| b.spell == spell).map(|b| b.value).sum())
        });
        (100 + mastery) * class_factor(class, weapon.kind)
    }
}

/// The level a strike applies: the lines of the weapon, or on a critical hit the same lines raised by the critical
/// bonus (the AP removal is not raised), drawn as `1d(max - min + 1)+(min - 1)` between the new minimum and maximum. The
/// target is the first fighter of the cell: no area, no target mask.
fn weapon_level(weapon: &Weapon, critical: bool) -> SpellLevel {
    let effects = weapon
        .effects
        .iter()
        .map(|line| {
            if !critical || line.id == NO_CRITICAL_BONUS {
                return line.clone();
            }
            let (min, max) = (line.min + weapon.critical_bonus, line.max + weapon.critical_bonus);
            Effect { min, max, dice: range_dice(min, max), ..line.clone() }
        })
        .collect();
    SpellLevel {
        ap: weapon.ap,
        min_range: weapon.min_range,
        max_range: weapon.max_range,
        line_of_sight: false,
        effects,
        area: String::new(),
        targets: Vec::new(),
        line_only: false,
        needs_empty: false,
        per_turn: 0,
        per_target: 0,
        cooldown: 0,
        modifiable_range: false,
        outcome: spells::Outcome::default(),
        needed_states: Vec::new(),
        forbidden_states: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
