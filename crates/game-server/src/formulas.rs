//! Fight formulas (S6): damage, heal, tackle, dodge, spell point cost, erosion. Read from the game's
//! formulas formulas, written here from the
//! description in `ESPECIFICACOES/42-formulas.md`; not yet proved against the running external server.
//!
//! The game computes damage in 32-bit floats and truncates toward zero where it casts to `int`; the functions keep
//! that order of operations so that the same inputs give the same numbers.
//!
//! A fighter's numbers are kept by effect id ([`FightStats`]), as the game keeps them: characteristics, damage
//! bonuses and resistances are all effects.

use std::collections::BTreeMap;

/// Effect ids the formulas read.
pub mod id {
    pub const STRENGTH: u32 = 118;
    pub const AGILITY: u32 = 119;
    pub const CHANCE: u32 = 123;
    pub const INTELLIGENCE: u32 = 126;
    pub const DAMAGE: u32 = 121;
    pub const PERCENT_DAMAGE: u32 = 138;
    /// Damage multiplier of the caster (`STATS_MULTIPLY_DOMMAGE`): each point is 100 % more damage.
    pub const MULTIPLY_DAMAGE: u32 = 114;
    /// Percent damage the target loses (`STATS_REM_PERDOM`), taken off the caster's factor.
    pub const REMOVE_PERCENT_DAMAGE: u32 = 186;
    /// Damage added to neutral and earth hits only.
    pub const PHYSICAL_DAMAGE: u32 = 142;
    pub const HEALS: u32 = 178;
    /// Reduction of physical damage (neutral, earth) and of magical damage (water, fire, air).
    pub const PHYSICAL_REDUCTION: u32 = 184;
    pub const MAGICAL_REDUCTION: u32 = 183;
    /// AP and MP as the game reads them: the buffs of the turn start add to the sheet's points.
    pub const AP: u32 = 111;
    pub const MP: u32 = 128;
    /// Wisdom (`STATS_ADD_SAGE`): read as it is, no loss taken off.
    pub const WISDOM: u32 = 124;
    pub const DODGE_AP: u32 = 160;
    pub const DODGE_MP: u32 = 161;
}

/// Element of a damage effect. The number is the game's element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Element {
    Neutral = 0,
    Earth = 1,
    Water = 2,
    Fire = 3,
    Air = 4,
}

impl Element {
    /// Element of a direct damage effect: 96 water, 97 earth, 98 air, 99 fire, 100 neutral.
    pub fn of_damage_effect(effect: u32) -> Option<Element> {
        match effect {
            96 => Some(Element::Water),
            97 => Some(Element::Earth),
            98 => Some(Element::Air),
            99 => Some(Element::Fire),
            100 => Some(Element::Neutral),
            _ => None,
        }
    }

    /// Element of a life steal effect (91 to 95): the element of the direct damage effect with the same place (91 water,
    /// 92 earth, 93 air, 94 fire, 95 neutral), in the order of the game.
    pub fn of_steal_effect(effect: u32) -> Option<Element> {
        match effect {
            91 => Some(Element::Water),
            92 => Some(Element::Earth),
            93 => Some(Element::Air),
            94 => Some(Element::Fire),
            95 => Some(Element::Neutral),
            _ => None,
        }
    }

    /// The characteristic that raises this element's damage. Neutral rides on strength, as in the game.
    fn characteristic(self) -> u32 {
        match self {
            Element::Neutral | Element::Earth => id::STRENGTH,
            Element::Water => id::CHANCE,
            Element::Fire => id::INTELLIGENCE,
            Element::Air => id::AGILITY,
        }
    }

    /// Percent resistance and fixed resistance of this element, in the game's ids. The fixed ids are the
    /// game's own pairing (neutral 241, earth 242, water 243, fire 240, air 244), kept as it is.
    fn resistances(self) -> (u32, u32) {
        match self {
            Element::Neutral => (214, 241),
            Element::Earth => (210, 242),
            Element::Water => (211, 243),
            Element::Fire => (213, 240),
            Element::Air => (212, 244),
        }
    }

    /// Percent and fixed resistances that only count against a character's hit (the game's PvP ones).
    fn player_resistances(self) -> (u32, u32) {
        match self {
            Element::Neutral => (254, 264),
            Element::Earth => (250, 260),
            Element::Water => (251, 261),
            Element::Fire => (253, 263),
            Element::Air => (252, 262),
        }
    }

    fn is_physical(self) -> bool {
        matches!(self, Element::Neutral | Element::Earth)
    }
}

/// Loss of each percent resistance 210 to 214, and of each fixed one 240 to 244.
const LOSSES_210: [u32; 5] = [215, 216, 217, 218, 219];
const LOSSES_240: [u32; 5] = [245, 246, 247, 248, 249];

/// A fighter's numbers by effect id (characteristics, damage, resistances, dodge). Missing ids are 0.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FightStats(BTreeMap<u32, i64>);

impl FightStats {
    /// The raw number kept under `effect` (no losses taken off; see [`FightStats::effect`]).
    pub fn get(&self, effect: u32) -> i64 {
        self.0.get(&effect).copied().unwrap_or(0)
    }

    /// The number the game reads for `effect`: the raw one with its losses taken off and its
    /// gains added (strength minus 157, intelligence minus 155, AP plus 120 minus 101 and 168, MP plus 78 minus 127
    /// and 169, each resistance minus its loss...), and a quarter of the wisdom added to both dodges.
    pub fn effect(&self, effect: u32) -> i64 {
        let raw = self.get(effect);
        let (plus, minus): (&[u32], &[u32]) = match effect {
            111 => (&[120], &[101, 168]),
            // 171 is the loss of the critical bonus: a stored malus changes the rate
            115 => (&[], &[171]),
            117 => (&[], &[116]),
            118 => (&[], &[157]),
            119 => (&[], &[154]),
            121 => (&[], &[145]),
            123 => (&[], &[152]),
            125 => (&[], &[153]),
            126 => (&[], &[155]),
            128 => (&[78], &[127, 169]),
            // 124 (wisdom) has no case in the game's getEffect: it reads raw, so no loss 156 here
            158 => (&[], &[159]),
            174 => (&[], &[175]),
            176 => (&[], &[177]),
            210..=214 => (&[], std::slice::from_ref(&LOSSES_210[(effect - 210) as usize])),
            240..=244 => (&[], std::slice::from_ref(&LOSSES_240[(effect - 240) as usize])),
            160 | 161 => {
                let loss = if effect == 160 { 162 } else { 163 };
                return raw - self.get(loss) + self.get(124) / 4;
            }
            _ => (&[], &[]),
        };
        raw + plus.iter().map(|&p| self.get(p)).sum::<i64>() - minus.iter().map(|&m| self.get(m)).sum::<i64>()
    }

    /// Adds `value` under `effect`, with the game's one renaming: 112 (damage) is kept as 121.
    pub fn add(&mut self, effect: u32, value: i64) {
        let effect = if effect == 112 { id::DAMAGE } else { effect };
        *self.0.entry(effect).or_insert(0) += value;
    }

    pub fn with(mut self, effect: u32, value: i64) -> Self {
        self.add(effect, value);
        self
    }

    /// The numbers of a monster grade from its seven resistances, in the order of the game's grade line: neutral,
    /// earth, fire, water, air (percent), then AP dodge and MP dodge (the grade's constructor).
    pub fn of_monster_resistances(r: &[i64; 7]) -> Self {
        let ids = [214, 210, 213, 211, 212, id::DODGE_AP, id::DODGE_MP];
        let mut s = FightStats::default();
        for (effect, value) in ids.into_iter().zip(r) {
            s.add(effect, *value);
        }
        s
    }

    /// The numbers of a monster grade (the grade): the seven resistances as in [`FightStats::of_monster_resistances`],
    /// then the optional characteristics `c1..c5` (strength, wisdom, intelligence, chance, agility) and damage numbers
    /// `i1..i4` (damage, percent damage, heals, summons) when the sheet has them. Wisdom is then overwritten by the
    /// sixth resistance (the AP dodge) times 3, as the game does for a grade with more than five resistances.
    pub fn of_monster_grade(r: &[i64; 7], characteristics: Option<[i64; 5]>, numbers: Option<[i64; 4]>) -> Self {
        let mut s = FightStats::of_monster_resistances(r);
        if let Some(c) = characteristics {
            for (effect, value) in [118, 124, 126, 123, 119].into_iter().zip(c) {
                s.add(effect, value);
            }
        }
        if let Some(i) = numbers {
            for (effect, value) in [121, 138, 178, 182].into_iter().zip(i) {
                s.add(effect, value);
            }
        }
        s.0.insert(124, r[5] * 3);
        s
    }

    /// The effects of an object effects text (`id#a#b#c#d` separated by `,`, numbers in hexadecimal), with the value
    /// rule of `items::Bonus::of_effects`: the fourth field when not zero, else the second.
    pub fn of_effects(text: &str) -> Self {
        let mut s = FightStats::default();
        for entry in text.split(',').filter(|e| !e.is_empty()) {
            let fields: Vec<&str> = entry.split('#').collect();
            let Some(effect) = fields.first().and_then(|x| u32::from_str_radix(x, 16).ok()) else { continue };
            let field = |i: usize| fields.get(i).and_then(|x| i64::from_str_radix(x, 16).ok());
            if let Some(value) = field(3).filter(|v| *v != 0).or_else(|| field(1)) {
                s.add(effect, value);
            }
        }
        s
    }
}

impl std::ops::AddAssign<&FightStats> for FightStats {
    fn add_assign(&mut self, other: &FightStats) {
        for (k, v) in &other.0 {
            self.add(*k, *v);
        }
    }
}

/// Who receives a hit: its numbers, and whether it is a character (its percent resistance is capped at 50).
pub struct Target<'a> {
    pub stats: &'a FightStats,
    pub is_character: bool,
}

/// Life a direct damage spell takes (spell case, no weapon, no buff): the roll raised by
/// the caster's characteristic of the element and percent damage, less the target's percent loss (186), plus 100 per
/// multiplier point (114), plus its fixed damage; then the target's percent
/// resistance (truncated), its fixed resistance and its physical or magical reduction. Never below 0; below 1 is 0.
///
/// `caster_is_character` adds the target's resistances against characters (the game's PvP ones; a monster has 0).
pub fn damage(roll: i64, element: Element, caster: &FightStats, caster_is_character: bool, target: &Target) -> i64 {
    damage_with_armour(roll, element, caster, caster_is_character, target, 0)
}

/// [`damage`] with the target's `armour` for this hit (see [`armour`]), taken after the percent resistance and before
/// the fixed one, as the game orders them.
pub fn damage_with_armour(
    roll: i64,
    element: Element,
    caster: &FightStats,
    caster_is_character: bool,
    target: &Target,
    armour: i64,
) -> i64 {
    damage_scaled(roll, 10_000, element, caster, caster_is_character, target, armour)
}

/// [`damage_with_armour`] for a roll that the hit scales first: `scale` is the factor in ten thousandths (the game's
/// weapon factor of a strike, the mastery and the class with the weapon; 10 000 for a spell).
pub fn damage_scaled(
    roll: i64,
    scale: i64,
    element: Element,
    caster: &FightStats,
    caster_is_character: bool,
    target: &Target,
    armour: i64,
) -> i64 {
    let characteristic = caster.effect(element.characteristic()).max(0) as f32;
    let percent = caster.effect(id::PERCENT_DAMAGE) as f32;
    // the game's factor: 100 + characteristic + percent damage - the target's loss + 100 per multiplier point
    let loss = target.stats.effect(id::REMOVE_PERCENT_DAMAGE) as f32;
    let multiplier = (caster.effect(id::MULTIPLY_DAMAGE) * 100) as f32;
    let mut fixed = caster.effect(id::DAMAGE) as f32;
    if element.is_physical() {
        fixed += caster.effect(id::PHYSICAL_DAMAGE) as f32;
    }
    let (rp, rf) = element.resistances();
    let mut res_percent = target.stats.effect(rp) as f32;
    let mut res_fixed = target.stats.effect(rf) as f32;
    if caster_is_character {
        let (pp, pf) = element.player_resistances();
        res_percent += target.stats.effect(pp) as f32;
        res_fixed += target.stats.effect(pf) as f32;
    }
    res_fixed +=
        target.stats.effect(if element.is_physical() { id::PHYSICAL_REDUCTION } else { id::MAGICAL_REDUCTION }) as f32;
    if target.is_character {
        res_percent = res_percent.min(50.0);
    }
    let mut num = scale as f32 / 10_000.0
        * (roll as f32 * ((100.0 + characteristic + percent - loss + multiplier) / 100.0))
        + fixed;
    let reduction = (num / 100.0 * res_percent) as i32 as f32;
    num -= reduction;
    num -= armour as f32;
    num -= res_fixed;
    if num < 1.0 {
        num = 0.0;
    }
    (num as i32).max(0) as i64
}

/// Who gives the characteristics of a damage armour buff (265) for a hit of `element`: the game's elemental armours
/// (spells 1/452 fire, 6/453 earth and neutral, 14/454 air, 18/451 water) count only against their element and with
/// the characteristics of the fighter who cast them; any other armour counts against every element with the
/// characteristics of the fighter who wears it. `None`: the armour does not count.
pub fn armour_owner(spell: u32, element: Element) -> Option<ArmourOwner> {
    let only = match spell {
        1 | 452 => &[Element::Fire][..],
        6 | 453 => &[Element::Earth, Element::Neutral][..],
        14 | 454 => &[Element::Air][..],
        18 | 451 => &[Element::Water][..],
        _ => return Some(ArmourOwner::Wearer),
    };
    only.contains(&element).then_some(ArmourOwner::Caster)
}

/// See [`armour_owner`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmourOwner {
    Caster,
    Wearer,
}

/// Damage one armour buff of `value` takes off a hit of `element`, with the characteristics `of` the fighter that
/// [`armour_owner`] names: `value × (100 + intelligence / 2 + characteristic of the element / 2) / 100`, divisions
/// rounded down. Both the 265 armours and the 105 reduction use it (the 105 always with the wearer).
pub fn armour(value: i64, element: Element, of: &FightStats) -> i64 {
    let intelligence = of.effect(id::INTELLIGENCE);
    let characteristic = of.effect(element.characteristic());
    value * (100 + intelligence / 2 + characteristic / 2) / 100
}

/// Maximum life a character loses for a hit it takes (the game's erosion): a tenth of the damage,
/// rounded down. Monsters do not lose maximum life.
pub fn erosion(damage: i64) -> i64 {
    damage.max(0) / 10
}

/// The rate of a critical hit of a character (spec 43, critical hit): `rate` is the spell's critical rate less the
/// caster's critical bonus (effect 115, which already subtracts the loss 171), and the agility (effect 119, negative
/// as 0) divides it by `ln(agility + 12)` with the factor 2.9901, truncated; never below 2.
pub fn critical_rate(rate: i64, agility: i64) -> i64 {
    let ln = ((agility.max(0) + 12) as f64).ln();
    ((rate as f64 * 2.9901 / ln).trunc() as i64).max(2)
}

/// Life a heal spell gives (the one a spell uses; not the item one): the roll raised by
/// the intelligence the game reads (after its loss; negative counts as 0), plus half of the heals
/// (`178`, the half is taken before the sum, as the game does), truncated.
pub fn heal(roll: i64, healer: &FightStats) -> i64 {
    let intelligence = healer.effect(id::INTELLIGENCE).max(0) as f64;
    let heals = healer.get(id::HEALS) / 2;
    (roll as f64 * ((100.0 + intelligence) / 100.0) + heals as f64) as i64
}

/// Takes `percent` off `damage` (effect 164), truncated toward zero, never below 0. A percent of 0 or less leaves the
/// damage; above 100 leaves 0.
pub fn reduce_by_percent(damage: i64, percent: i64) -> i64 {
    if damage <= 0 || percent <= 0 {
        return damage.max(0);
    }
    damage * (100 - percent.min(100)) / 100
}

/// Chance, in percent, that a fighter tackles another, from both agilities.
pub fn tackle_chance(tackler_agility: i64, target_agility: i64) -> i64 {
    let mut div = tackler_agility + target_agility + 50;
    if div == 0 {
        div = 1;
    }
    300 * (tackler_agility + 25) / div - 100
}

/// AP or MP the target loses to a removal of `value` points: one roll per point, from 0 to
/// 100 with `draw`, against a chance that falls as the target has fewer points left and as its dodge beats the caster's.
/// `left` is the target's points now, `max` its points of a turn; dodges of 0 or less count as 1.
pub fn points_lost(
    value: i64,
    left: i64,
    max: i64,
    caster_dodge: i64,
    target_dodge: i64,
    mut draw: impl FnMut() -> i64,
) -> i64 {
    let caster = if caster_dodge <= 0 { 1.0 } else { caster_dodge as f32 };
    let target = if target_dodge <= 0 { 1.0 } else { target_dodge as f32 };
    // the game divides by the maximum as it is: a maximum of 0 gives an infinite or a NaN chance
    let max = max as f32;
    let mut lost = 0;
    for _ in 0..value {
        let pts = (left - lost) as f32;
        let x = pts / max * caster / target * 0.5 * 100.0;
        // Rounding half up, also below zero (-0.5 is 0); NaN is 0 and an infinity the largest int, which
        // is what the `as` cast gives
        let chance = (f64::from(x) + 0.5).floor() as i32;
        if i64::from(chance) >= draw() {
            lost += 1;
        }
    }
    lost
}

/// Spell points to raise a spell to level `level` from level 1: 1 + 2 +... + (level - 1).
pub fn spell_cost(level: i64) -> i64 {
    (1..level).sum()
}

/// Characteristic points (capital) one gained level gives (spec 42 §3).
pub const CAPITAL_PER_LEVEL: u32 = 5;
/// Spell points one gained level gives (spec 42 §3).
pub const SPELL_POINTS_PER_LEVEL: u32 = 1;

/// Characteristic points one point of base vitality costs (spec 42 §3: every class but the class 11).
pub const VITALITY_COST: u32 = 1;

/// Characteristic points and spell points for `gained` levels (spec 42 §3).
pub fn level_points(gained: u32) -> (u32, u32) {
    (gained.saturating_mul(CAPITAL_PER_LEVEL), gained.saturating_mul(SPELL_POINTS_PER_LEVEL))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monster(r: [i64; 7]) -> FightStats {
        FightStats::of_monster_resistances(&r)
    }

    #[test]
    fn plain_roll_without_characteristics_or_resistances_is_the_damage() {
        let none = FightStats::default();
        let t = Target { stats: &none, is_character: false };
        assert_eq!(damage(12, Element::Fire, &none, true, &t), 12);
    }

    #[test]
    fn characteristic_and_percent_damage_raise_the_roll_and_fixed_damage_adds() {
        // 10 * (100 + 50 + 20) / 100 + 3 = 20
        let caster = FightStats::default().with(id::INTELLIGENCE, 50).with(id::PERCENT_DAMAGE, 20).with(id::DAMAGE, 3);
        let none = FightStats::default();
        let t = Target { stats: &none, is_character: false };
        assert_eq!(damage(10, Element::Fire, &caster, true, &t), 20);
        // the other elements ignore intelligence: 10 * 1.2 + 3 = 15
        assert_eq!(damage(10, Element::Air, &caster, true, &t), 15);
    }

    #[test]
    fn neutral_rides_on_strength_and_takes_physical_damage() {
        let caster = FightStats::default().with(id::STRENGTH, 100).with(id::PHYSICAL_DAMAGE, 4);
        let none = FightStats::default();
        let t = Target { stats: &none, is_character: false };
        assert_eq!(damage(10, Element::Neutral, &caster, true, &t), 24);
        assert_eq!(damage(10, Element::Water, &caster, true, &t), 10);
    }

    #[test]
    fn negative_characteristic_counts_as_zero() {
        let caster = FightStats::default().with(id::CHANCE, -30);
        let none = FightStats::default();
        let t = Target { stats: &none, is_character: false };
        assert_eq!(damage(10, Element::Water, &caster, true, &t), 10);
    }

    #[test]
    fn monster_percent_resistance_is_truncated_then_fixed_is_taken() {
        // earth is the second of the seven: 25 %. 33 - trunc(33 * 0.25 = 8.25) = 25
        let m = monster([0, 25, 0, 0, 0, 0, 0]);
        let none = FightStats::default();
        let t = Target { stats: &m, is_character: false };
        assert_eq!(damage(33, Element::Earth, &none, true, &t), 25);
        // fire is the third: 0 % here
        assert_eq!(damage(33, Element::Fire, &none, true, &t), 33);
        let fixed = m.clone().with(242, 5);
        let t = Target { stats: &fixed, is_character: false };
        assert_eq!(damage(33, Element::Earth, &none, true, &t), 20);
    }

    #[test]
    fn the_seven_monster_resistances_land_on_their_elements() {
        let m = monster([10, 20, 30, 40, 50, 6, 7]);
        let none = FightStats::default();
        let t = Target { stats: &m, is_character: false };
        let hit = |e| damage(100, e, &none, true, &t);
        assert_eq!(
            [hit(Element::Neutral), hit(Element::Earth), hit(Element::Fire), hit(Element::Water), hit(Element::Air)],
            [90, 80, 70, 60, 50]
        );
        assert_eq!((m.get(id::DODGE_AP), m.get(id::DODGE_MP)), (6, 7));
    }

    #[test]
    fn a_character_keeps_at_most_fifty_percent_resistance() {
        let armoured = FightStats::default().with(211, 80);
        let none = FightStats::default();
        let character = Target { stats: &armoured, is_character: true };
        let monster = Target { stats: &armoured, is_character: false };
        assert_eq!(damage(100, Element::Water, &none, false, &character), 50);
        assert_eq!(damage(100, Element::Water, &none, false, &monster), 20);
    }

    #[test]
    fn resistances_against_characters_count_only_for_a_character_caster() {
        let t_stats = FightStats::default().with(251, 10).with(261, 2);
        let none = FightStats::default();
        let t = Target { stats: &t_stats, is_character: false };
        assert_eq!(damage(100, Element::Water, &none, true, &t), 88);
        assert_eq!(damage(100, Element::Water, &none, false, &t), 100);
    }

    #[test]
    fn reductions_split_physical_and_magical() {
        let t_stats = FightStats::default().with(id::PHYSICAL_REDUCTION, 7).with(id::MAGICAL_REDUCTION, 3);
        let none = FightStats::default();
        let t = Target { stats: &t_stats, is_character: false };
        assert_eq!(damage(20, Element::Earth, &none, true, &t), 13);
        assert_eq!(damage(20, Element::Fire, &none, true, &t), 17);
    }

    #[test]
    fn damage_never_goes_below_zero() {
        let t_stats = FightStats::default().with(id::MAGICAL_REDUCTION, 50);
        let none = FightStats::default();
        let t = Target { stats: &t_stats, is_character: false };
        assert_eq!(damage(10, Element::Air, &none, true, &t), 0);
    }

    #[test]
    fn erosion_is_a_tenth_rounded_down() {
        assert_eq!([erosion(9), erosion(10), erosion(57), erosion(-3)], [0, 1, 5, 0]);
    }

    #[test]
    fn heal_rides_on_intelligence_and_adds_half_the_heals() {
        // 10 * 1.5 = 15, plus 4 / 2 = 2 (the spell formula, not the item one that adds all of the heals)
        let h = FightStats::default().with(id::INTELLIGENCE, 50).with(id::HEALS, 4);
        assert_eq!(heal(10, &h), 17);
        assert_eq!(heal(10, &FightStats::default().with(id::INTELLIGENCE, -20)), 10);
        // the heals are halved before the sum, and the total truncates: 7 * 1.0 + 3 / 2 = 8
        assert_eq!(heal(7, &FightStats::default().with(id::HEALS, 3)), 8);
    }

    #[test]
    fn steal_effects_keep_the_element_of_the_damage_in_the_same_order() {
        let steal = [91, 92, 93, 94, 95].map(Element::of_steal_effect);
        let damage = [96, 97, 98, 99, 100].map(Element::of_damage_effect);
        assert_eq!(steal, damage);
        assert_eq!(Element::of_steal_effect(90), None);
    }

    #[test]
    fn tackle_chance_follows_both_agilities() {
        assert_eq!(tackle_chance(0, 0), 50);
        assert_eq!(tackle_chance(100, 0), 150);
        assert_eq!(tackle_chance(0, 100), -50);
    }

    #[test]
    fn heal_reads_intelligence_as_the_game_does_after_its_losses() {
        // the game's getEffect(126): 100 minus the loss 155 (40) is 60, so 100 * 1.6 = 160, not 200
        let h = FightStats::default().with(id::INTELLIGENCE, 100).with(155, 40);
        assert_eq!(heal(100, &h), 160);
    }

    #[test]
    fn wisdom_has_no_loss_of_its_own_in_the_game() {
        // Stats.getEffect has no case for 124 (wisdom): the number read is the raw one, a loss 156 is not taken off
        let s = FightStats::default().with(124, 10).with(156, 3);
        assert_eq!(s.effect(124), 10);
    }

    #[test]
    fn damage_multiplier_and_the_target_loss_of_percent_damage_enter_the_factor() {
        let none = FightStats::default();
        let t_none = Target { stats: &none, is_character: false };
        // 100 % per multiplier point: 10 * (100 + 100) / 100 = 20
        let doubled = FightStats::default().with(id::MULTIPLY_DAMAGE, 1);
        assert_eq!(damage(10, Element::Neutral, &doubled, true, &t_none), 20);
        // the target's 186 takes 20 off the factor: 10 * 80 / 100 = 8
        let loss = FightStats::default().with(id::REMOVE_PERCENT_DAMAGE, 20);
        let t_loss = Target { stats: &loss, is_character: false };
        assert_eq!(damage(10, Element::Neutral, &none, true, &t_loss), 8);
    }

    #[test]
    fn points_lost_rounds_a_negative_chance_half_up_as_the_game() {
        // the second point finds 1 point below zero: chance = -1 / 100 * 0.5 * 100 = -0.5, which Math.round takes to 0,
        // so a roll of 0 still loses it (Rust's round would take it to -1 and keep it)
        assert_eq!(points_lost(2, 0, 100, 1, 1, || 0), 2);
    }

    #[test]
    fn points_lost_divides_by_a_zero_maximum_as_the_game() {
        // 1 point / 0 maximum is infinite in the game, so it is the largest int: a roll of 60 still loses
        assert_eq!(points_lost(1, 1, 0, 1, 1, || 60), 1);
    }

    #[test]
    fn points_lost_rolls_once_per_point() {
        // equal dodges, full points: 50 % per point; rolls 49 (lost), 60 (kept), 0 (lost)
        let mut rolls = [49, 60, 0].into_iter();
        assert_eq!(points_lost(3, 6, 6, 10, 10, || rolls.next().unwrap()), 2);
        // a target with no points left: a roll of 0 still meets the chance of 0 once (the game's quirk), then the
        // points left go below 0 and the chance with them
        assert_eq!(points_lost(2, 0, 6, 10, 10, || 0), 1);
        assert_eq!(points_lost(2, 0, 6, 10, 10, || 1), 0);
    }

    #[test]
    fn spell_cost_is_the_triangle_before_the_level() {
        assert_eq!([spell_cost(1), spell_cost(2), spell_cost(5), spell_cost(6)], [0, 1, 10, 15]);
    }

    #[test]
    fn object_effects_read_into_stats() {
        // 7e = 126 intelligence, 0x14 = 20; 8a = 138 percent damage, fixed 0x0a = 10
        let s = FightStats::of_effects("7e#14#0#0#0d0+20,8a#5#0#a#0d0+10,zz#1");
        assert_eq!((s.get(id::INTELLIGENCE), s.get(id::PERCENT_DAMAGE)), (20, 10));
    }

    #[test]
    fn damage_effects_map_to_elements() {
        let e: Vec<_> = (95..=101).map(Element::of_damage_effect).collect();
        assert_eq!(
            e,
            [
                None,
                Some(Element::Water),
                Some(Element::Earth),
                Some(Element::Air),
                Some(Element::Fire),
                Some(Element::Neutral),
                None
            ]
        );
    }

    #[test]
    fn losses_and_gains_count_in_the_effect() {
        let s = FightStats::default()
            .with(id::STRENGTH, 50)
            .with(157, 20)
            .with(111, 6)
            .with(120, 2)
            .with(101, 1)
            .with(124, 40)
            .with(id::DODGE_AP, 3)
            .with(162, 1)
            .with(212, 30)
            .with(217, 10)
            .with(112, 4);
        assert_eq!(s.effect(id::STRENGTH), 30);
        assert_eq!(s.effect(111), 7);
        assert_eq!(s.effect(id::DODGE_AP), 3 - 1 + 10, "a quarter of the wisdom");
        assert_eq!(s.effect(212), 20);
        assert_eq!(s.effect(id::DAMAGE), 4, "112 is kept as 121");
    }

    #[test]
    fn armour_rides_on_intelligence_and_the_element_and_is_taken_before_fixed_resistance() {
        let wearer = FightStats::default().with(id::INTELLIGENCE, 100).with(id::STRENGTH, 40);
        // 10 * (100 + 50 + 20) / 100 = 17 against earth; against fire the characteristic is intelligence: 10 * 2 = 20
        assert_eq!(armour(10, Element::Earth, &wearer), 17);
        assert_eq!(armour(10, Element::Fire, &wearer), 20);
        let target = FightStats::default().with(242, 3).with(210, 50);
        let none = FightStats::default();
        let t = Target { stats: &target, is_character: false };
        // 40 - trunc(40 * 0.5) = 20, minus 17 armour, minus 3 fixed = 0
        assert_eq!(damage_with_armour(40, Element::Earth, &none, true, &t, 17), 0);
        assert_eq!(damage_with_armour(40, Element::Earth, &none, true, &t, 5), 12);
    }

    #[test]
    fn elemental_armours_count_only_against_their_element() {
        assert_eq!(armour_owner(1, Element::Fire), Some(ArmourOwner::Caster));
        assert_eq!(armour_owner(1, Element::Water), None);
        assert_eq!(armour_owner(6, Element::Neutral), Some(ArmourOwner::Caster));
        assert_eq!(armour_owner(453, Element::Earth), Some(ArmourOwner::Caster));
        assert_eq!(armour_owner(18, Element::Water), Some(ArmourOwner::Caster));
        assert_eq!(armour_owner(14, Element::Fire), None);
        assert_eq!(armour_owner(999, Element::Air), Some(ArmourOwner::Wearer));
    }

    #[test]
    fn the_critical_rate_falls_with_agility_and_never_goes_below_two() {
        assert_eq!(critical_rate(10, 0), 12, "trunc(10 * 2.9901 / ln 12)");
        assert_eq!(critical_rate(10, -5), 12, "a negative agility counts as 0");
        assert_eq!(critical_rate(30, 88), 19, "ln 100 is about 4.605");
        assert_eq!(critical_rate(3, 100), 2, "trunc(1.9) is 1, raised to 2");
        assert_eq!(critical_rate(-5, 0), 2, "a bonus above the rate still leaves 2");
    }

    /// The reference's removal chance, written from its code with its float arithmetic: every point is lost when the draw
    /// (0 to 100) is at most `round(pts / max * caster / target * 0.5 * 100)`, the dodges below 1 counting as 1.
    fn reference_points_lost(value: i64, left: i64, max: i64, caster: i64, target: i64, draws: &[i64]) -> i64 {
        let caster = if caster <= 0 { 1.0_f32 } else { caster as f32 };
        let target = if target <= 0 { 1.0_f32 } else { target as f32 };
        let mut lost = 0;
        for i in 0..value {
            let pts = (left - lost) as f32;
            let chance =
                (((pts / max as f32 * caster / target) as f64 * 0.5) as f32 * 100.0_f32 + 0.5_f32).floor() as i64;
            if chance >= draws[i as usize] {
                lost += 1;
            }
        }
        lost
    }

    #[test]
    fn the_points_lost_follow_the_reference_over_a_grid_of_cases() {
        // (value, points left, points of a turn, dodge of the caster, dodge of the target)
        let cases = [
            (1, 6, 6, 1, 1),
            (2, 6, 6, 10, 1),
            (2, 3, 6, 10, 10),
            (4, 6, 6, 4, 12),
            (3, 1, 3, 0, 0),
            (2, 4, 6, -3, 7),
            (5, 9, 6, 20, 2),
            (1, 0, 6, 5, 5),
        ];
        for (value, left, max, caster, target) in cases {
            for base in [0_i64, 7, 23, 49, 50, 51, 77, 100] {
                let draws: Vec<i64> = (0..value).map(|i| (base + i * 13) % 101).collect();
                let mut at = 0;
                let got = points_lost(value, left, max, caster, target, || {
                    at += 1;
                    draws[at - 1]
                });
                assert_eq!(
                    got,
                    reference_points_lost(value, left, max, caster, target, &draws),
                    "{value} points of {left}/{max}, dodges {caster} against {target}, draws {draws:?}"
                );
            }
        }
    }

    #[test]
    fn a_monster_dodge_is_its_sixth_resistance_and_a_quarter_of_the_wisdom_it_made_from_it() {
        // the reference reads a grade's AP dodge from the sixth resistance, sets its wisdom to three times that number
        // and adds a quarter of the wisdom to both dodges: 6 + 18 / 4 = 10
        let grade = FightStats::of_monster_grade(&[0, 0, 0, 0, 0, 6, 8], Some([0, 40, 0, 0, 0]), None);
        assert_eq!(grade.effect(id::WISDOM), 18, "the wisdom is read as it is");
        assert_eq!((grade.effect(id::DODGE_AP), grade.effect(id::DODGE_MP)), (6 + 18 / 4, 8 + 18 / 4));
    }

    /// The heal of the reference (`calculFinalHealCac` for a spell: the rank times `(100 + intelligence) / 100`, plus half
    /// of the heals, cut to a whole number), with its whole-number halving.
    fn reference_heal(rank: i64, intelligence: i64, heals: i64) -> i64 {
        let intelligence = intelligence.max(0) as f64;
        (rank as f64 * ((100.00 + intelligence) / 100.0) + (heals / 2) as f64) as i64
    }

    #[test]
    fn the_heal_follows_the_reference_over_a_grid_of_cases() {
        for rank in [1, 5, 8, 13, 20, 31] {
            for intelligence in [-20, 0, 1, 33, 100, 215] {
                for heals in [0, 1, 7, 20, 41] {
                    let healer = FightStats::default().with(id::INTELLIGENCE, intelligence).with(id::HEALS, heals);
                    assert_eq!(
                        heal(rank, &healer),
                        reference_heal(rank, intelligence, heals),
                        "rank {rank}, intelligence {intelligence}, heals {heals}"
                    );
                }
            }
        }
    }

    /// The reference's `getTacleChance` (written from its code): `300 * (a + 25) / (a + b + 50) - 100` in whole numbers.
    #[test]
    fn the_tackle_chance_follows_the_reference() {
        for (a, b) in [(0, 0), (100, 0), (0, 100), (40, 40), (200, 100), (-25, -25)] {
            let div = if a + b + 50 == 0 { 1 } else { a + b + 50 };
            let reference = 300 * (a + 25) / div - 100;
            assert_eq!(tackle_chance(a, b), reference, "{a} against {b}");
        }
    }
}
