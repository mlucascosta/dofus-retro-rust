//! Tests of the Disciple (IA 18) and IA 20 monster (IA 20), spec 44 §90.

use super::glyphs::{DISCIPLE_IA, IA_20};
use super::*;
use crate::fight::test_support::*;

fn table() -> SpellTable {
    let spells = ["1072", "1073", "445", "949"];
    let rows: String = spells.iter().map(|s| format!("{s}:1:1:0:20:0:100,4,4,0,100,1d1+0\n")).collect();
    let types: String = spells.iter().map(|s| format!("{s}:0\n")).collect();
    SpellTable::parse(&rows).unwrap().with_types(&types).unwrap()
}

/// A fight where `MONSTER` has the IA `ia` and all four spells, on the cell 4 diagonal steps from the hero, the other
/// monster being the monster 1045 (monster 1045) far from it.
fn fight_with(ia: u8) -> (Grid, Fight, SpellTable) {
    let (g, mut fight) = started();
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 4));
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.ia = ia;
    m.spells = vec![(1072, 1), (1073, 1), (445, 1), (949, 1)];
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER - 1).unwrap().template = Some(1045);
    (g, fight, table())
}

fn count(fight: &Fight, spell: u32) -> usize {
    fight.launches(MONSTER, spell).len()
}

fn push_glyph(fight: &mut Fight, table: &SpellTable, caster: i64, cell: i32) {
    fight.glyphs.push(Glyph {
        caster,
        cell,
        size: 1,
        spell: 1072,
        inner: (1072, table.level(1072, 1).unwrap().clone()),
        duration: 2,
        color: 0,
        placer_targets: Vec::new(),
    });
}

#[test]
fn the_disciple_takes_the_even_state_of_the_monster_1045_and_casts_its_glyph_on_itself() {
    let (g, mut fight, table) = fight_with(DISCIPLE_IA);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER - 1).unwrap().states.insert(30, 3);
    let mut out = Vec::new();
    fight.disciple_turn(&g, &table, MONSTER, 1, &mut out);
    assert!(!fight.fighter_has_state(MONSTER - 1, 30), "the monster 1045 loses the state");
    assert!(fight.fighter_has_state(MONSTER, 30), "the Disciple gets it");
    assert!(count(&fight, 1072) > 0 && count(&fight, 1073) == 0, "the even glyph only");
}

#[test]
fn the_disciple_with_no_state_on_the_monster_1045_does_nothing() {
    let (g, mut fight, table) = fight_with(DISCIPLE_IA);
    let mut out = Vec::new();
    fight.disciple_turn(&g, &table, MONSTER, 1, &mut out);
    assert_eq!(count(&fight, 1072) + count(&fight, 1073), 0);
}

#[test]
fn a_disciple_whose_cast_did_not_happen_buffs_itself_on_its_glyph_and_walks_to_the_monster_1045() {
    let (g, mut fight, table) = fight_with(DISCIPLE_IA);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER - 1).unwrap().states.insert(29, 3);
    set_mp_ap(&mut fight, MONSTER, 3, 0); // no AP: the cast does not happen
    let cell = fight.cell_of(MONSTER);
    push_glyph(&mut fight, &table, MONSTER, cell);
    let monster_1045 = fight.cell_of(MONSTER - 1);
    let before = g.distance(cell, monster_1045);
    let mut out = Vec::new();
    fight.disciple_turn(&g, &table, MONSTER, 1, &mut out);
    let me = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert!(me.buffs.iter().any(|b| b.effect == 128 && b.value == 1), "the buff 128 on its glyph cell");
    assert!(fight.fighter_has_state(MONSTER, 29));
    assert!(g.distance(fight.cell_of(MONSTER), monster_1045) < before, "with MP left it walks to the monster 1045");
}

#[test]
fn ia20_walks_to_the_foe_and_attacks_on_a_free_cell_next_to_it() {
    let (g, mut fight, table) = fight_with(IA_20);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 2));
    let mut out = Vec::new();
    fight.ia20_turn(&g, &table, MONSTER, 1, &mut out);
    let casts = fight.launches(MONSTER, 949);
    assert!(!casts.is_empty(), "the attack is cast");
    assert!(casts.iter().all(|c| c.target.is_none()), "on a free cell, not on the foe");
}

#[test]
fn ia20_on_its_glyph_teleports_next_to_the_foe_once() {
    let (g, mut fight, table) = fight_with(IA_20);
    let cell = fight.cell_of(MONSTER);
    set_mp_ap(&mut fight, MONSTER, 0, 6); // it cannot walk away from its glyph
    push_glyph(&mut fight, &table, MONSTER, cell);
    let mut out = Vec::new();
    fight.ia20_turn(&g, &table, MONSTER, 1, &mut out);
    assert_eq!(count(&fight, 445), 1, "cast once: coop is on after it, and the second step does not cast again");
}

#[test]
fn ia20_with_a_foe_far_away_attacks_a_cell_on_the_way_to_it() {
    let (g, mut fight, table) = fight_with(IA_20);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 6));
    set_mp_ap(&mut fight, MONSTER, 0, 6); // it cannot walk, so the foe stays far
    let mut out = Vec::new();
    fight.ia20_turn(&g, &table, MONSTER, 1, &mut out);
    let casts = fight.launches(MONSTER, 949);
    assert!(!casts.is_empty(), "the attack is cast even with the foe out of reach");
    assert!(casts.iter().all(|c| c.target.is_none()), "on a free cell, not on the foe");
}
