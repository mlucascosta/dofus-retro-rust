//! Tests of the weapon strike.

use super::*;
use crate::fight::test_support::*;
use crate::items::WeaponSheet;

/// The sheet of a sword-like weapon: 4 AP, range 1 to 1, no critical, no failure, a critical bonus of 6.
fn sheet() -> WeaponSheet {
    WeaponSheet {
        ap: 4,
        min_range: 1,
        max_range: 1,
        critical_rate: 0,
        failure_rate: 0,
        critical_bonus: 6,
        two_handed: false,
    }
}

/// A weapon of `kind` with the damage line `100#4#4#0#1d1+3` (a neutral hit of 4).
fn weapon(kind: u32, sheet: &WeaponSheet) -> Weapon {
    Weapon::of_item(kind, sheet, "64#4#4#0#1d1+3")
}

/// A started fight of the character (class 8) wearing `weapon`, with the monster `distance` cells away on a line.
fn fight_with(weapon: Option<Weapon>, distance: i32) -> (Grid, Fight) {
    let g = grid();
    let line = HeroLine { class: 8, ..HeroLine::default() };
    let hero = Hero { weapon, line, ..hero() };
    let mut fight = Fight::new(&g, 1, 200, 150, hero, &members(), &cells()).unwrap();
    fight.set_ready(1, true);
    let mut at = 200;
    for _ in 0..distance {
        at = g.neighbor(at, 3, true);
    }
    set_cell(&mut fight, MONSTER, at);
    big_monster(&mut fight);
    (g, fight)
}

/// The monster has 500 life, so that a hit never takes the rest.
fn big_monster(fight: &mut Fight) {
    set_life(fight, MONSTER, 500);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().max_life = 500;
}

fn strike(fight: &mut Fight, g: &Grid) -> Vec<ServerMessage> {
    let cell = fight.cell_of(MONSTER);
    fight.strike(1, g, cell, &SpellTable::default())
}

fn kinds(out: &[ServerMessage]) -> Vec<i32> {
    out.iter().filter_map(|m| if let ServerMessage::GameAction { kind, .. } = m { Some(*kind) } else { None }).collect()
}

#[test]
fn the_damage_lines_of_an_item_text_become_effects_with_their_dice() {
    let w = Weapon::of_item(6, &sheet(), "64#1#7#0#1d7+0,7d#a#0#0#0d0+10,76#1#2#0#1d2+0,6c#3#5#0#1d3+2");
    let lines: Vec<(u32, i64, i64, Option<spells::Dice>)> =
        w.effects.iter().map(|e| (e.id, e.min, e.max, e.dice)).collect();
    assert_eq!(
        lines,
        vec![
            (100, 1, 7, Some(spells::Dice { count: 1, faces: 7, add: 0 })),
            (108, 3, 5, Some(spells::Dice { count: 1, faces: 3, add: 2 })),
        ],
        "the characteristics and the other entries are not damage lines"
    );
    assert_eq!((w.kind, w.ap, w.min_range, w.max_range), (6, 4, 1, 1));
}

#[test]
fn a_strike_sends_303_the_damage_and_the_ap_and_takes_the_ap() {
    let (g, mut fight) = fight_with(Some(weapon(6, &sheet())), 1);
    let cell = fight.cell_of(MONSTER);
    let out = strike(&mut fight, &g);
    assert_eq!(
        kinds(&out),
        vec![303, 100, 102],
        "the strike, the life taken and the AP spent, in the game's order: {out:?}"
    );
    assert!(matches!(&out[0], ServerMessage::ActionStarted(1)), "{out:?}");
    assert!(
        out.iter().any(
            |m| matches!(m, ServerMessage::GameAction { kind: 303, fields, .. } if fields == &["1", &cell.to_string()])
        ),
        "{out:?}"
    );
    assert!(out
        .iter()
        .any(|m| matches!(m, ServerMessage::GameAction { kind: 102, fields, .. } if fields[1] == "1,-4")));
    assert!(matches!(out.last(), Some(ServerMessage::ActionFinishedBy { id: 1, .. })), "{out:?}");
    assert_eq!(life_of(&fight, MONSTER), 496, "the line hits for 4");
    assert_eq!(fight.fighters[0].ap, 6 - 4);
}

#[test]
fn a_strike_without_the_ap_or_out_of_the_range_is_refused_with_its_notice() {
    let (g, mut fight) = fight_with(Some(weapon(6, &sheet())), 2);
    let out = strike(&mut fight, &g);
    assert!(
        matches!(&out[0], ServerMessage::Info { code, params: Some(p) } if code == "1171" && p == "1~1~2"),
        "{out:?}"
    );
    assert_eq!((fight.fighters[0].ap, life_of(&fight, MONSTER)), (6, 500), "a refusal costs nothing");
    let (g, mut fight) = fight_with(Some(weapon(6, &sheet())), 1);
    fight.fighters[0].ap = 3;
    let out = strike(&mut fight, &g);
    assert!(
        matches!(&out[0], ServerMessage::Info { code, params: Some(p) } if code == "1170" && p == "3~4"),
        "{out:?}"
    );
    assert_eq!(life_of(&fight, MONSTER), 500);
}

#[test]
fn a_strike_out_of_turn_is_refused() {
    let (g, mut fight) = fight_with(Some(weapon(6, &sheet())), 1);
    let cell = fight.cell_of(MONSTER);
    assert_eq!(fight.strike(2, &g, cell, &SpellTable::default()), refused());
}

#[test]
fn a_critical_failure_sends_305_and_ends_the_turn_without_a_hit() {
    let failing = WeaponSheet { failure_rate: 1, ..sheet() };
    let (g, mut fight) = fight_with(Some(weapon(6, &failing)), 1);
    let out = strike(&mut fight, &g);
    assert!(kinds(&out).contains(&305), "{out:?}");
    assert!(!kinds(&out).contains(&303) && !kinds(&out).contains(&100), "nothing applies: {out:?}");
    assert_eq!(life_of(&fight, MONSTER), 500);
    assert!(
        out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(1))),
        "the turn of the character ended: {out:?}"
    );
}

#[test]
fn a_critical_hit_sends_301_after_the_303_and_raises_the_lines_by_the_bonus() {
    let critical = WeaponSheet { critical_rate: 2, ..sheet() };
    let (g, mut fight) = fight_with(Some(weapon(6, &critical)), 1);
    let (mut criticals, mut normals) = (0, 0);
    for _ in 0..40 {
        fight.fighters[0].ap = 6;
        set_life(&mut fight, MONSTER, 500);
        let out = strike(&mut fight, &g);
        let lost = 500 - life_of(&fight, MONSTER);
        if kinds(&out).contains(&301) {
            criticals += 1;
            let at = |k: i32| kinds(&out).iter().position(|x| *x == k).unwrap();
            assert!(at(303) < at(301) && at(301) < at(100), "303, then 301, then the life: {out:?}");
            assert_eq!(lost, 4 + 6, "the critical bonus is added to the minimum and the maximum");
        } else {
            normals += 1;
            assert_eq!(lost, 4);
        }
    }
    assert!(criticals > 0 && normals > 0, "{criticals} criticals and {normals} normal strikes of 40");
}

#[test]
fn the_critical_bonus_of_the_agility_and_the_critical_stat_lowers_the_rate() {
    let rate = WeaponSheet { critical_rate: 20, ..sheet() };
    let count = |agility: i64| {
        let g = grid();
        let line = HeroLine { class: 8, ..HeroLine::default() };
        let stats = FightStats::default().with(crate::items::effect::AGILITY, agility);
        let hero = Hero { weapon: Some(weapon(6, &rate)), line, stats, ..hero() };
        let mut fight = Fight::new(&g, 1, 200, 150, hero, &members(), &cells()).unwrap();
        fight.set_ready(1, true);
        let at = g.neighbor(200, 3, true);
        set_cell(&mut fight, MONSTER, at);
        big_monster(&mut fight);
        let mut criticals = 0;
        for _ in 0..400 {
            fight.fighters[0].ap = 6;
            set_life(&mut fight, MONSTER, 50_000);
            criticals += kinds(&strike(&mut fight, &g)).iter().filter(|k| **k == 301).count();
        }
        criticals
    };
    let (low, high) = (count(0), count(300));
    assert!(high > low, "the agility raises the criticals: {low} then {high}");
}

#[test]
fn the_class_of_the_wielder_and_the_weapon_mastery_scale_the_damage() {
    // a line of 100 neutral: the class 8 wields a sword at 100 %, a hammer at 95 %, anything else at 90 %
    let line = "64#64#64#0#1d1+99";
    let damage = |kind: u32, mastery: i64| {
        let (g, mut fight) = fight_with(Some(Weapon::of_item(kind, &sheet(), line)), 1);
        if mastery != 0 {
            let mastery_spell = match kind {
                6 => 391,
                7 => 393,
                _ => 392,
            };
            fight.add_buff(1, 1, 999, mastery, -1, mastery_spell);
        }
        strike(&mut fight, &g);
        500 - life_of(&fight, MONSTER)
    };
    assert_eq!(damage(6, 0), 100, "sword");
    assert_eq!(damage(7, 0), 95, "hammer");
    assert_eq!(damage(2, 0), 90, "bow");
    assert_eq!(damage(6, 10), 110, "the mastery of the sword adds its percent");
    assert_eq!(damage(2, 10), 99, "the mastery of the bow (392)");
}

#[test]
fn the_characteristic_of_the_element_raises_a_strike_as_it_does_a_spell() {
    let g = grid();
    let stats = FightStats::default().with(crate::items::effect::STRENGTH, 100);
    let line = HeroLine { class: 8, ..HeroLine::default() };
    let hero = Hero { weapon: Some(weapon(6, &sheet())), line, stats, ..hero() };
    let mut fight = Fight::new(&g, 1, 200, 150, hero, &members(), &cells()).unwrap();
    fight.set_ready(1, true);
    set_cell(&mut fight, MONSTER, g.neighbor(200, 3, true));
    big_monster(&mut fight);
    strike(&mut fight, &g);
    assert_eq!(life_of(&fight, MONSTER), 500 - 8, "4 raised by 100 % of strength");
}

#[test]
fn a_strike_on_an_empty_cell_still_costs_the_ap() {
    let (g, mut fight) = fight_with(Some(weapon(6, &sheet())), 1);
    let empty = g.neighbor(200, 1, true);
    let out = fight.strike(1, &g, empty, &SpellTable::default());
    assert_eq!(kinds(&out), vec![303, 102], "{out:?}");
    assert_eq!(fight.fighters[0].ap, 2);
}

#[test]
fn without_a_weapon_the_strike_casts_the_fist_spell() {
    let (g, mut fight) = fight_with(None, 1);
    let table = SpellTable::parse("0:1:4:1:1:0:100,2,6,0,0,1d5+1\n").unwrap();
    let cell = fight.cell_of(MONSTER);
    let out = fight.strike(1, &g, cell, &table);
    assert!(kinds(&out).contains(&300), "the fist is the spell 0: {out:?}");
    let lost = 500 - life_of(&fight, MONSTER);
    assert!((2..=6).contains(&lost), "1d5+1: {lost}");
    assert_eq!(fight.fighters[0].ap, 2);
}

/// A second monster (the id below the first) on the cell next to the hero in direction `d`.
fn flank(fight: &mut Fight, g: &Grid, d: u8) -> i64 {
    let other = MONSTER - 1;
    let at = g.neighbor(fight.cell_of(1), d, false);
    set_cell(fight, other, at);
    set_life(fight, other, 500);
    fight.fighters.iter_mut().find(|f| f.id == other).unwrap().max_life = 500;
    other
}

#[test]
fn a_type_4_weapon_also_hits_the_fighters_on_the_sides_of_the_wielder() {
    let (g, mut fight) = fight_with(Some(weapon(4, &sheet())), 1);
    let other = flank(&mut fight, &g, 2);
    strike(&mut fight, &g);
    assert!(life_of(&fight, MONSTER) < 500, "the target");
    assert!(life_of(&fight, other) < 500, "the fighter next to the wielder in the turned direction");
}

#[test]
fn a_type_7_weapon_hits_the_sides_too_and_a_sword_hits_only_the_target() {
    let (g, mut fight) = fight_with(Some(weapon(7, &sheet())), 1);
    let other = flank(&mut fight, &g, 4);
    strike(&mut fight, &g);
    assert!(life_of(&fight, MONSTER) < 500 && life_of(&fight, other) < 500);
    let (g, mut fight) = fight_with(Some(weapon(6, &sheet())), 1);
    let other = flank(&mut fight, &g, 4);
    strike(&mut fight, &g);
    assert!(life_of(&fight, MONSTER) < 500 && life_of(&fight, other) == 500, "a sword has no zone");
}

#[test]
fn a_strike_off_the_straight_lines_hits_only_the_first_fighter_of_the_cell() {
    let long = WeaponSheet { max_range: 3, ..sheet() };
    let (g, mut fight) = fight_with(Some(weapon(4, &long)), 0);
    let near = g.neighbor(g.neighbor(200, 3, true), 1, true);
    set_cell(&mut fight, MONSTER, near);
    let other = flank(&mut fight, &g, 2);
    fight.strike(1, &g, near, &SpellTable::default());
    assert!(life_of(&fight, MONSTER) < 500 && life_of(&fight, other) == 500);
}

#[test]
fn a_weapon_of_type_83_always_fumbles_and_spends_nothing() {
    let (g, mut fight) = fight_with(Some(weapon(83, &sheet())), 1);
    let out = strike(&mut fight, &g);
    assert_eq!(kinds(&out).first(), Some(&305), "{out:?}");
    assert_eq!(life_of(&fight, MONSTER), 500);
    assert_eq!(fight.fighters[0].ap, 6, "no AP are spent");
    assert!(out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(1))), "the turn ended: {out:?}");
}

#[test]
fn a_healing_weapon_heals_the_fighter_it_reaches_up_to_its_top_heal() {
    let healing = Weapon::of_item(6, &sheet(), "").with_model(7172);
    assert_eq!(healing.heal, Some(100));
    let (g, mut fight) = fight_with(Some(healing), 1);
    set_life(&mut fight, MONSTER, 100);
    let out = strike(&mut fight, &g);
    let life = life_of(&fight, MONSTER);
    assert!((101..=200).contains(&life), "healed from 1 to 100, got {life}");
    assert!(kinds(&out).contains(&100), "{out:?}");
    assert_eq!(Weapon::of_item(6, &sheet(), "").with_model(1).heal, None);
}
