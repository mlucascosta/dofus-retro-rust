//! Fight formulas (S6): damage, heal, tackle, dodge, spell point cost, erosion. Read from the reference server's
//! formulas (the reference `common/, original in the store, branch `original`) and written here from the
//! description in `ESPECIFICACOES/42-formulas.md`; not yet proved against the running `the server` (rig, ferramentas externas).
//!
//! The reference computes damage in 32-bit floats and truncates toward zero where it casts to `int`; the functions keep
//! that order of operations so that the same inputs give the same numbers.
//!
//! A fighter's numbers are kept by effect id ([`FightStats`]), as the reference keeps them: characteristics, damage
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
    /// Damage added to neutral and earth hits only.
    pub const PHYSICAL_DAMAGE: u32 = 142;
    pub const HEALS: u32 = 178;
    /// Reduction of physical damage (neutral, earth) and of magical damage (water, fire, air).
    pub const PHYSICAL_REDUCTION: u32 = 184;
    pub const MAGICAL_REDUCTION: u32 = 183;
    pub const DODGE_AP: u32 = 160;
    pub const DODGE_MP: u32 = 161;
}

/// Element of a damage effect. The number is the reference's element (`Constant.ELEMENT_*`).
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
    /// 92 earth, 93 air, 94 fire, 95 neutral), in the order of the reference.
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

    /// The characteristic that raises this element's damage. Neutral rides on strength, as in the reference.
    fn characteristic(self) -> u32 {
        match self {
            Element::Neutral | Element::Earth => id::STRENGTH,
            Element::Water => id::CHANCE,
            Element::Fire => id::INTELLIGENCE,
            Element::Air => id::AGILITY,
        }
    }

    /// Percent resistance and fixed resistance of this element, in the reference's ids. The fixed ids are the
    /// reference's own pairing (neutral 241, earth 242, water 243, fire 240, air 244), kept as it is.
    fn resistances(self) -> (u32, u32) {
        match self {
            Element::Neutral => (214, 241),
            Element::Earth => (210, 242),
            Element::Water => (211, 243),
            Element::Fire => (213, 240),
            Element::Air => (212, 244),
        }
    }

    /// Percent and fixed resistances that only count against a character's hit (the reference's PvP ones).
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

/// A fighter's numbers by effect id (characteristics, damage, resistances, dodge). Missing ids are 0.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FightStats(BTreeMap<u32, i64>);

impl FightStats {
    pub fn get(&self, effect: u32) -> i64 {
        self.0.get(&effect).copied().unwrap_or(0)
    }

    pub fn add(&mut self, effect: u32, value: i64) {
        *self.0.entry(effect).or_insert(0) += value;
    }

    pub fn with(mut self, effect: u32, value: i64) -> Self {
        self.add(effect, value);
        self
    }

    /// The numbers of a monster grade from its seven resistances, in the order of the reference's grade line: neutral,
    /// earth, fire, water, air (percent), then AP dodge and MP dodge (`MonsterGrade` constructor).
    pub fn of_monster_resistances(r: &[i64; 7]) -> Self {
        let ids = [214, 210, 213, 211, 212, id::DODGE_AP, id::DODGE_MP];
        let mut s = FightStats::default();
        for (effect, value) in ids.into_iter().zip(r) {
            s.add(effect, *value);
        }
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

/// Life a direct damage spell takes (`Formulas.calculFinalDommage`, spell case, no weapon, no buff): the roll raised by
/// the caster's characteristic of the element and percent damage, plus its fixed damage; then the target's percent
/// resistance (truncated), its fixed resistance and its physical or magical reduction. Never below 0; below 1 is 0.
///
/// `caster_is_character` adds the target's resistances against characters (the reference's PvP ones; a monster has 0).
pub fn damage(roll: i64, element: Element, caster: &FightStats, caster_is_character: bool, target: &Target) -> i64 {
    let characteristic = caster.get(element.characteristic()).max(0) as f32;
    let percent = caster.get(id::PERCENT_DAMAGE) as f32;
    let mut fixed = caster.get(id::DAMAGE) as f32;
    if element.is_physical() {
        fixed += caster.get(id::PHYSICAL_DAMAGE) as f32;
    }
    let (rp, rf) = element.resistances();
    let mut res_percent = target.stats.get(rp) as f32;
    let mut res_fixed = target.stats.get(rf) as f32;
    if caster_is_character {
        let (pp, pf) = element.player_resistances();
        res_percent += target.stats.get(pp) as f32;
        res_fixed += target.stats.get(pf) as f32;
    }
    res_fixed +=
        target.stats.get(if element.is_physical() { id::PHYSICAL_REDUCTION } else { id::MAGICAL_REDUCTION }) as f32;
    if target.is_character {
        res_percent = res_percent.min(50.0);
    }
    let mut num = roll as f32 * ((100.0 + characteristic + percent) / 100.0) + fixed;
    let reduction = (num / 100.0 * res_percent) as i32 as f32;
    num -= reduction;
    num -= res_fixed;
    if num < 1.0 {
        num = 0.0;
    }
    (num as i32).max(0) as i64
}

/// Maximum life a character loses for a hit it takes (the reference's erosion, `removePdvMax`): a tenth of the damage,
/// rounded down. Monsters do not lose maximum life.
pub fn erosion(damage: i64) -> i64 {
    damage.max(0) / 10
}

/// Life a heal spell gives (`Formulas.calculFinalHealCac`, the one a spell uses; not the item one): the roll raised by
/// intelligence (negative counts as 0), plus half of the heals (`178`, the half is taken before the sum, as the
/// reference does), truncated.
pub fn heal(roll: i64, healer: &FightStats) -> i64 {
    let intelligence = healer.get(id::INTELLIGENCE).max(0) as f64;
    let heals = healer.get(id::HEALS) / 2;
    (roll as f64 * ((100.0 + intelligence) / 100.0) + heals as f64) as i64
}

/// Chance, in percent, that a fighter tackles another (`Formulas.getTacleChance`), from both agilities.
pub fn tackle_chance(tackler_agility: i64, target_agility: i64) -> i64 {
    let mut div = tackler_agility + target_agility + 50;
    if div == 0 {
        div = 1;
    }
    300 * (tackler_agility + 25) / div - 100
}

/// AP or MP the target loses to a removal of `value` points (`Formulas.getPointsLost`): one roll per point, from 0 to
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
    let max = max.max(1) as f32;
    let mut lost = 0;
    for _ in 0..value {
        let pts = (left - lost) as f32;
        let chance = ((pts / max * caster / target * 0.5) as f64 as f32 * 100.0).round();
        if chance >= draw() as f32 {
            lost += 1;
        }
    }
    lost
}

/// Spell points to raise a spell to level `level` from level 1 (`Formulas.spellCost`): 1 + 2 + ... + (level - 1).
pub fn spell_cost(level: i64) -> i64 {
    (1..level).sum()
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
    fn points_lost_rolls_once_per_point() {
        // equal dodges, full points: 50 % per point; rolls 49 (lost), 60 (kept), 0 (lost)
        let mut rolls = [49, 60, 0].into_iter();
        assert_eq!(points_lost(3, 6, 6, 10, 10, || rolls.next().unwrap()), 2);
        // a target with no points left: a roll of 0 still meets the chance of 0 once (the reference's quirk), then the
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
}
