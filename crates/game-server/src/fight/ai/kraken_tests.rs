//! Tests of the Kraken's tentacle (IA 11), spec 44 §87.

use super::*;
use crate::fight::test_support::*;

fn table() -> SpellTable {
    let spells = ["1096", "1097", "261"];
    let rows: String = spells.iter().map(|s| format!("{s}:1:1:0:8:0:100,4,4,0,100,1d1+0\n")).collect();
    let types: String = spells.iter().map(|s| format!("{s}:0\n")).collect();
    let targets: String = spells.iter().map(|s| format!("{s}:1:Cb:-:0:0:0:0:0:0\n")).collect();
    SpellTable::parse(&rows).unwrap().with_types(&types).unwrap().with_targets(&targets).unwrap()
}

/// A fight where `MONSTER` is the tentacle with `spells`, on the cell 4 diagonal steps from the hero, the other monster dead.
fn tentacle(spells: &[u32]) -> (Grid, Fight, SpellTable) {
    let (g, mut fight) = started();
    set_life(&mut fight, MONSTER - 1, 0);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 4));
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.ia = kraken::KRAKEN_IA;
    m.spells = spells.iter().map(|&s| (s, 1)).collect();
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    (g, fight, table())
}

fn targets(fight: &Fight, spell: u32) -> Vec<Option<i64>> {
    fight.launches(MONSTER, spell).iter().map(|c| c.target).collect()
}

#[test]
fn the_tentacle_casts_the_kraken_spell_on_itself_and_on_a_foe_next_to_it() {
    let (g, mut fight, table) = tentacle(&[1096]);
    set_cell(&mut fight, 1, along(&g, 200, 3, 3));
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    let t = targets(&fight, 1096);
    assert!(t.contains(&Some(1)), "at the foe next to it: {t:?}");
    assert!(t.contains(&Some(MONSTER)), "at itself: {t:?}");
}

#[test]
fn a_state_spell_waits_for_its_state_and_stops_when_the_next_state_is_there() {
    let (g, mut fight, table) = tentacle(&[1097]);
    let mut out = Vec::new();
    fight.kraken_turn(&g, &table, MONSTER, 1, &mut out);
    assert!(targets(&fight, 1097).is_empty(), "no state 31, no cast");
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.insert(31, 3);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.insert(32, 3);
    fight.kraken_turn(&g, &table, MONSTER, 2, &mut out);
    assert!(targets(&fight, 1097).is_empty(), "state 32 ahead, no cast");
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.remove(&32);
    fight.kraken_turn(&g, &table, MONSTER, 3, &mut out);
    assert!(targets(&fight, 1097).contains(&Some(MONSTER)), "state 31 alone casts");
}

#[test]
fn the_tentacle_walks_to_a_foe_not_next_to_it() {
    let (g, mut fight, table) = tentacle(&[]);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(g.distance(fight.cell_of(MONSTER), 200) < 4, "it came nearer");
}

#[test]
fn the_nearest_foe_leaves_the_summons_for_the_second_pass_and_a_tie_goes_to_the_last() {
    let (g, mut fight) = started();
    let other = MONSTER - 1;
    // two foes of team 0 at the same distance from the monster
    {
        let f = fight.fighters.iter_mut().find(|f| f.id == other).unwrap();
        f.team = 0;
    }
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
    let around = g.neighbor(fight.cell_of(MONSTER), 1, true);
    set_cell(&mut fight, 1, around);
    let beside = g.neighbor(fight.cell_of(MONSTER), 5, true);
    set_cell(&mut fight, other, beside);
    let walk: Vec<i64> = fight.game_walk().into_iter().map(|i| fight.fighters[i].id).collect();
    let last = *walk.iter().rev().find(|&&i| i == 1 || i == other).unwrap();
    assert_eq!(fight.foe_within(&g, MONSTER, 0, 10), Some(last), "the last of the tie");
    // the second one is a summon: the first pass leaves it out
    fight.fighters.iter_mut().find(|f| f.id == other).unwrap().summoner = Some(1);
    assert_eq!(fight.foe_within(&g, MONSTER, 0, 10), Some(1));
    set_life(&mut fight, 1, 0);
    assert_eq!(fight.foe_within(&g, MONSTER, 0, 10), Some(other), "the second pass takes the summon");
    assert_eq!(fight.foe_within(&g, MONSTER, 5, 10), None, "out of the distance");
}

#[test]
fn the_best_zone_is_the_cell_that_reaches_the_most_foes() {
    let (g, mut fight, table) = tentacle(&[261]);
    // a second foe next to the hero: a circle of size 1 on the right cell reaches both
    let other = MONSTER - 1;
    {
        let f = fight.fighters.iter_mut().find(|f| f.id == other).unwrap();
        f.team = 0;
        f.life = 10;
    }
    set_cell(&mut fight, other, g.neighbor(200, 5, true));
    let l = table.level(261, 1).unwrap();
    let best = fight.best_target_zone(&g, MONSTER, 261, l);
    assert_eq!(best / 1000, 2, "both foes");
    let cell = best % 1000;
    let zone = [
        cell,
        g.neighbor(cell, 1, true),
        g.neighbor(cell, 3, true),
        g.neighbor(cell, 5, true),
        g.neighbor(cell, 7, true),
    ];
    assert!(zone.contains(&200) && zone.contains(&g.neighbor(200, 5, true)));
    // the same cell is cast at by the monster turn
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(!fight.launches(MONSTER, 261).is_empty(), "cast at the best cell {cell}");
}

#[test]
fn a_spell_with_no_zone_has_no_best_zone() {
    let (g, fight, _) = tentacle(&[261]);
    let table = SpellTable::parse("261:1:1:0:8:0:100,4,4,0,100,1d1+0\n").unwrap();
    assert_eq!(fight.best_target_zone(&g, MONSTER, 261, table.level(261, 1).unwrap()), 0);
}
