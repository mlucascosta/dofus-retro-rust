//! Tests of the barrel (IA 107) and the boss helper (IA 23), spec 44 §86.

use super::*;
use crate::fight::test_support::*;

const THROW: u32 = 1674;
const RELEASE: u32 = 1675;

/// The table of the barrel's two spells: a throw of range 1 to 10 without line of sight and a release of range 0.
fn barrel_table() -> SpellTable {
    SpellTable::parse("1674:1:1:1:10:0:100,4,4,0,100,1d1+0\n1675:1:1:0:0:0:100,4,4,0,100,1d1+0\n")
        .unwrap()
        .with_types("1674:0\n1675:0\n")
        .unwrap()
}

/// A fight where `MONSTER` is the barrel on the cell 3 steps from the hero along a diagonal, the other monster far off the
/// diagonals, and both spells known.
fn barrel_fight() -> (Grid, Fight, SpellTable, i32) {
    let (g, mut fight) = started();
    let table = barrel_table();
    let cell = along(&g, 200, 3, 3);
    set_cell(&mut fight, MONSTER, cell);
    let off = g.neighbor(g.neighbor(cell, 1, true), 3, true);
    set_cell(&mut fight, MONSTER - 1, off);
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.ia = TONNEAU_IA;
    m.spells = vec![(THROW, 1), (RELEASE, 1)];
    m.max_ap = 6;
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    (g, fight, table, cell)
}

fn targets(fight: &Fight, spell: u32) -> Vec<Option<i64>> {
    fight.launches(MONSTER, spell).iter().map(|c| c.target).collect()
}

#[test]
fn the_barrel_throws_at_the_foe_in_line_once_per_turn() {
    let (g, mut fight, table, _) = barrel_fight();
    let mut out = Vec::new();
    fight.tonneau_turn(&g, &table, MONSTER, 1, &mut out);
    assert_eq!(targets(&fight, THROW), vec![Some(1)], "one throw at the hero, none repeated in the four steps");
    assert!(targets(&fight, RELEASE).is_empty());
}

#[test]
fn the_barrel_does_not_throw_at_a_foe_next_to_it_or_off_the_diagonals() {
    let (g, mut fight, table, _) = barrel_fight();
    let mut out = Vec::new();
    set_cell(&mut fight, 1, along(&g, 200, 3, 2)); // next to the barrel
    fight.tonneau_turn(&g, &table, MONSTER, 1, &mut out);
    assert!(targets(&fight, THROW).is_empty(), "next to it");
    let off = g.neighbor(g.neighbor(200, 1, true), 3, true);
    set_cell(&mut fight, 1, off);
    fight.tonneau_turn(&g, &table, MONSTER, 2, &mut out);
    assert!(targets(&fight, THROW).is_empty(), "off the diagonals");
}

#[test]
fn the_barrel_throws_at_an_ally_only_with_the_soul_state() {
    let (g, mut fight, table, cell) = barrel_fight();
    let mut out = Vec::new();
    set_cell(&mut fight, 1, g.neighbor(g.neighbor(200, 1, true), 3, true));
    let ally = MONSTER - 1;
    set_cell(&mut fight, ally, along(&g, cell, 1, 3));
    fight.tonneau_turn(&g, &table, MONSTER, 1, &mut out);
    assert!(targets(&fight, THROW).is_empty(), "an ally without the state");
    fight.fighters.iter_mut().find(|f| f.id == ally).unwrap().states.insert(1, 3);
    fight.tonneau_turn(&g, &table, MONSTER, 2, &mut out);
    assert_eq!(targets(&fight, THROW), vec![Some(ally)]);
}

#[test]
fn a_carried_barrel_casts_the_release_on_itself() {
    let (g, mut fight, table, cell) = barrel_fight();
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().carried_by = Some(1);
    let mut out = Vec::new();
    fight.tonneau_turn(&g, &table, MONSTER, 1, &mut out);
    assert!(!targets(&fight, RELEASE).is_empty(), "the release at its own cell {cell}");
    assert!(targets(&fight, THROW).is_empty(), "no throw while carried");
}

#[test]
fn the_barrel_monster_turn_is_the_turn_of_ia_107() {
    let (g, mut fight, table, _) = barrel_fight();
    let mut out = Vec::new();
    fight.monster_turn(&g, &table, MONSTER, &mut out);
    assert_eq!(targets(&fight, THROW), vec![Some(1)]);
}

/// A fight where `MONSTER` is the helper (IA 23) with the heal spell of `healing_monster`, its ally 3 cells away.
fn helper_fight() -> (Grid, Fight, SpellTable) {
    let (g, mut fight) = started();
    let table = healing_monster(&mut fight);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = HELPER_IA;
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    let ally = MONSTER - 1;
    set_cell(&mut fight, MONSTER, 300);
    set_cell(&mut fight, ally, along(&g, 300, 3, 3));
    (g, fight, table)
}

#[test]
fn the_helper_walks_to_its_nearest_friend() {
    let (g, mut fight, table) = helper_fight();
    let ally = MONSTER - 1;
    let mut out = Vec::new();
    fight.monster_turn(&g, &table, MONSTER, &mut out);
    assert_eq!(g.distance(fight.cell_of(MONSTER), fight.cell_of(ally)), 1, "next to the friend");
}

#[test]
fn the_helper_next_to_a_hurt_friend_heals_it() {
    let (g, mut fight, table) = helper_fight();
    let ally = MONSTER - 1;
    set_cell(&mut fight, ally, g.neighbor(300, 3, true));
    fight.fighters.iter_mut().find(|f| f.id == ally).unwrap().max_life = 60;
    set_life(&mut fight, ally, 30);
    set_mp_ap(&mut fight, MONSTER, 3, 2); // the AP of one heal
    let mut out = Vec::new();
    fight.monster_turn(&g, &table, MONSTER, &mut out);
    assert_eq!(life_of(&fight, ally), 40, "healed once by the spell's 10: the AP allow one heal");
}
