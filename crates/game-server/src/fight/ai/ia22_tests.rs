//! Tests of the IA 22 monster boss (IA 22), spec 44 §92.

use super::*;
use crate::fight::test_support::*;

/// The boss with the teleport 1041 (reach 1 to 3, a damage stand-in) and the vulnerability 1039 (on itself, a buff),
/// the other monster out of the fight, at `cell`, with `ap` base AP and MP to walk.
fn boss(cell: i32, ap: i64, spells: Vec<(u32, u8)>) -> (Grid, Fight, SpellTable) {
    let (g, mut fight) = started();
    set_life(&mut fight, MONSTER - 1, 0);
    set_cell(&mut fight, MONSTER, cell);
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.ia = ia22::IA_22;
    m.spells = spells;
    m.max_ap = ap;
    set_mp_ap(&mut fight, MONSTER, 3, 8);
    let table = SpellTable::parse("1041:1:2:1:3:0:100,4,4\n1039:1:2:0:0:0:100,4,4\n1038:1:1:0:0:0:100,4,4\n")
        .unwrap()
        .with_types("1041:0\n1039:1\n1038:1\n")
        .unwrap();
    (g, fight, table)
}

#[test]
fn the_boss_teleports_at_the_foe_in_reach_and_walks_away() {
    let g = grid();
    // two cells away: next to the hero the boss would be tackled
    let cell = cells().into_iter().find(|&c| g.distance(200, c) == 2).unwrap();
    let (g, mut fight, table) = boss(cell, 8, vec![(1041, 1)]);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(!fight.launches(MONSTER, 1041).is_empty(), "the teleport was cast at the hero");
    assert_ne!(fight.cell_of(MONSTER), cell, "it walked away");
}

#[test]
fn the_boss_far_from_the_foe_walks_to_it_and_then_teleports() {
    let g = grid();
    let far = cells().into_iter().find(|&c| g.distance(200, c) == 5).unwrap();
    let (g, mut fight, table) = boss(far, 8, vec![(1041, 1)]);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(!fight.launches(MONSTER, 1041).is_empty(), "after the walk the teleport was cast");
}

#[test]
fn with_14_base_ap_the_boss_casts_the_vulnerability_on_itself_first() {
    let g = grid();
    let cell = next_to(&g, 200);
    let (g, mut fight, table) = boss(cell, 14, vec![(1039, 1), (1041, 1)]);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(!fight.launches(MONSTER, 1039).is_empty(), "the vulnerability was cast");
    assert!(!fight.launches(MONSTER, 1041).is_empty(), "then the teleport branch ran");
}

#[test]
fn with_14_base_ap_and_no_vulnerability_the_boss_buffs_and_walks_to_the_foe_without_teleporting() {
    let g = grid();
    let far = cells().into_iter().find(|&c| g.distance(200, c) == 5).unwrap();
    let (g, mut fight, table) = boss(far, 14, vec![(1038, 1), (1041, 1)]);
    let before = g.distance(far, 200);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(!fight.launches(MONSTER, 1038).is_empty(), "the buff was cast on itself");
    assert!(fight.launches(MONSTER, 1041).is_empty(), "no teleport in this branch");
    assert!(g.distance(fight.cell_of(MONSTER), 200) < before, "it walked towards the hero");
}

#[test]
fn the_boss_without_a_foe_alive_does_nothing() {
    let g = grid();
    let (g, mut fight, table) = boss(next_to(&g, 200), 8, vec![(1041, 1)]);
    set_life(&mut fight, 1, 0);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(fight.launches(MONSTER, 1041).is_empty());
}
