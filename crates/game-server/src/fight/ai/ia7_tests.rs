//! Tests of the collector's AI (model 7), spec 44 §93.

use super::*;
use crate::fight::test_support::*;

const BUFF: u32 = 451;
const DEBUFF: u32 = 460;
const ROCK: u32 = 458;
const SHIELD: u32 = 459;

/// The collector (the first monster, the other out of the fight) on `cell` with the given spells and AP. Every spell
/// reaches 0 to 10 cells without line of sight; the buffs and the shield are on itself.
fn collector(cell: i32, spells: Vec<(u32, u8)>, ap: i64) -> (Grid, Fight, SpellTable) {
    let (g, mut fight) = started();
    set_life(&mut fight, MONSTER - 1, 0);
    set_cell(&mut fight, MONSTER, cell);
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.ia = crate::fight::collector::COLLECTOR_IA;
    m.spells = spells;
    set_mp_ap(&mut fight, MONSTER, 3, ap);
    let table = SpellTable::parse(
        "451:1:4:0:0:0:100,4,4\n458:1:1:1:10:0:100,4,4\n459:1:1:0:0:0:100,4,4\n460:1:1:1:12:0:100,4,4\n",
    )
    .unwrap()
    .with_types("451:1\n458:0\n459:1\n460:0\n")
    .unwrap();
    (g, fight, table)
}

fn two_away(g: &Grid) -> i32 {
    cells().into_iter().find(|&c| g.distance(200, c) == 2).unwrap()
}

#[test]
fn the_collector_buffs_itself_then_casts_the_shield() {
    let g = grid();
    let (g, mut fight, table) = collector(two_away(&g), vec![(BUFF, 1), (SHIELD, 1)], 5);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    // the buff costs 4 of the 5 AP, so one cast leaves no second buff and the phase goes on
    assert_eq!(fight.launches(MONSTER, BUFF).len(), 1, "the buff on itself");
    assert!(!fight.launches(MONSTER, SHIELD).is_empty(), "the shield on itself");
}

#[test]
fn the_collector_attacks_the_nearest_foe_with_a_guild_spell() {
    let g = grid();
    let attack = 457;
    let (g, mut fight, _) = collector(two_away(&g), vec![(attack, 1)], 6);
    let table = SpellTable::parse("457:1:1:1:10:0:100,4,4\n").unwrap().with_types("457:0\n").unwrap();
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert_eq!(fight.launches(MONSTER, attack).len(), 1, "one cast at the hero");
}

#[test]
fn the_rock_is_cast_only_where_it_hits_two_fighters() {
    let g = grid();
    let (g, mut fight, table) = collector(two_away(&g), vec![(ROCK, 1)], 6);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(fight.launches(MONSTER, ROCK).is_empty(), "the hero alone: no rock");
    // a second foe next to the hero: the rock reaches both
    let (g, mut fight, table) = collector(two_away(&g), vec![(ROCK, 1)], 6);
    set_life(&mut fight, MONSTER - 1, 50);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER - 1).unwrap().team = 0;
    set_cell(&mut fight, MONSTER - 1, next_to(&g, 200));
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(!fight.launches(MONSTER, ROCK).is_empty(), "two fighters on the rock: it is cast");
}

#[test]
fn the_collector_debuffs_a_foe_with_more_than_one_buff() {
    let g = grid();
    let (g, mut fight, table) = collector(two_away(&g), vec![(DEBUFF, 1)], 6);
    // no buff on the hero: nothing to debuff
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(fight.launches(MONSTER, DEBUFF).is_empty());
    let (g, mut fight, table) = collector(two_away(&g), vec![(DEBUFF, 1)], 6);
    fight.add_buff(1, 1, 111, 1, 3, 1);
    fight.add_buff(1, 1, 112, 1, 3, 1);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(!fight.launches(MONSTER, DEBUFF).is_empty(), "two buffs: the debuff is cast");
}
