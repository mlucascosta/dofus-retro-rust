//! Tests of the giant Kralamour (IA 10), spec 44 §88.

use super::*;
use crate::fight::test_support::*;

/// The giant with the two summon spells 1107 (monster 424) and 1108 (monster 1092), room for `limit` summons and the
/// AP to cast both; the other monster is out of the fight.
fn giant(limit: i64) -> (Grid, Fight, SpellTable) {
    let (g, mut fight) = started();
    set_life(&mut fight, MONSTER - 1, 0);
    let sheet = members()[0].2.clone();
    fight.summon_sheets = [((424, 1), sheet.clone()), ((1092, 1), sheet)].into_iter().collect();
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.ia = kralamour::KRALAMOUR_IA;
    m.spells = vec![(1107, 1), (1108, 1)];
    m.stats.add(182, limit);
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    let table = SpellTable::parse("1107:1:1:0:30:0:181,424,1\n1108:1:1:0:30:0:181,1092,1\n").unwrap();
    (g, fight, table)
}

fn alive(fight: &Fight, template: u32) -> usize {
    fight.fighters.iter().filter(|f| f.life > 0 && f.template == Some(template)).count()
}

#[test]
fn the_giant_summons_each_monster_once_and_leaves_a_spell_whose_monster_lives() {
    let (g, mut fight, table) = giant(5);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert_eq!(alive(&fight, 424), 1, "one of the first");
    assert_eq!(alive(&fight, 1092), 1, "one of the second");
}

#[test]
fn a_summon_takes_off_the_state_of_the_first_monster_alive() {
    let (g, mut fight, table) = giant(5);
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.states.extend([(35, 3), (36, 3), (38, 3)]);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    let states: Vec<i64> = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().states.keys().copied().collect();
    assert_eq!(states, vec![36], "states 35 and 38 are gone, the state of a monster not summoned stays");
}

#[test]
fn the_giant_attacks_a_foe_in_reach_and_does_not_walk() {
    let (g, mut fight, _) = started_with_a_melee_spell();
    let cell = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, cell);
    let table = SpellTable::parse("7:1:3:1:1:0:100,4,4\n").unwrap().with_types("7:0\n").unwrap();
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.ia = kralamour::KRALAMOUR_IA;
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(!fight.launches(MONSTER, 7).is_empty(), "it cast the attack at the hero");
    assert_eq!(fight.cell_of(MONSTER), cell, "it did not move");
}

#[test]
fn the_giant_far_from_every_foe_does_nothing() {
    let (g, mut fight, _) = started_with_a_melee_spell();
    let far = cells().into_iter().find(|&c| g.distance(200, c) >= 6).unwrap();
    set_cell(&mut fight, MONSTER, far);
    let table = SpellTable::parse("7:1:3:1:1:0:100,4,4\n").unwrap().with_types("7:0\n").unwrap();
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = kralamour::KRALAMOUR_IA;
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(fight.launches(MONSTER, 7).is_empty());
    assert_eq!(fight.cell_of(MONSTER), far, "no walk in this model");
}
