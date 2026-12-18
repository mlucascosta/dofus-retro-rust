//! Tests of the ia110_121 AIs (IA 110 to 121), spec 44 §91.

use super::*;
use crate::fight::test_support::*;

const SPELLS: [u32; 18] = [62, 68, 65, 87, 83, 51, 52, 54, 150, 172, 177, 173, 687, 1676, 1678, 1677, 4, 3];

fn table() -> SpellTable {
    let rows: String = SPELLS.iter().map(|s| format!("{s}:1:1:0:8:0:100,4,4,0,100,1d1+0\n")).collect();
    let types: String = SPELLS.iter().map(|s| format!("{s}:0\n")).collect();
    SpellTable::parse(&rows).unwrap().with_types(&types).unwrap()
}

/// A fight where `MONSTER` is a ia110_121 of the model `ia`, 3 diagonal steps from the hero, with all the test spells and the
/// other monster dead.
fn ia110_121(ia: u8) -> (Grid, Fight, SpellTable) {
    let (g, mut fight) = started();
    set_life(&mut fight, MONSTER - 1, 0);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.ia = ia;
    m.spells = SPELLS.iter().map(|&s| (s, 1)).collect();
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    (g, fight, table())
}

fn count(fight: &Fight, spell: u32) -> usize {
    fight.launches(MONSTER, spell).len()
}

#[test]
fn the_class9_casts_its_far_shot_on_itself_with_no_summoner_then_stops_at_the_phase_that_reads_the_summoner() {
    let (g, mut fight, table) = ia110_121(121);
    let mut out = Vec::new();
    fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
    assert_eq!(count(&fight, 172), 1, "phase 0: the far shot on itself, once");
    // phase 1 reads the cell of the summoner without a check: the game fails there and nothing more is played
    assert_eq!(count(&fight, 177), 0, "the machine stopped before the slowing arrow");
}

#[test]
fn a_phase_that_reads_the_summoner_cell_stops_the_machine_when_there_is_none() {
    // class 7 (phase 0) and class 5 (phase 1) read it first; the foe in reach would have been hit by the next phases
    for (ia, spell) in [(119, 123), (117, 87)] {
        let (g, mut fight, table) = ia110_121(ia);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells = vec![(spell, 1), (132, 1), (94, 1)];
        let mut out = Vec::new();
        fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
        assert_eq!(count(&fight, spell), 0, "IA {ia}: nothing after the failed step");
    }
}

#[test]
fn a_step_that_walks_to_the_summoner_does_nothing_when_there_is_none_and_the_machine_goes_on() {
    // class 2 phase 0 (spell 23) with no summoner is a no-op, and phase 1 does not need the summoner's cell checked first
    let (g, mut fight, _) = ia110_121(114);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells = vec![(23, 1), (24, 1)];
    let rows = "23:1:1:0:8:0:100,4,4,0,100,1d1+0\n24:1:1:0:8:0:100,4,4,0,100,1d1+0\n";
    let table = SpellTable::parse(rows).unwrap().with_types("23:0\n24:0\n").unwrap();
    let mut out = Vec::new();
    fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
    assert_eq!(count(&fight, 23), 0, "no summoner, no cast of the 23");
    assert!(count(&fight, 24) >= 1, "the machine reached the phase that attacks the foe");
}

#[test]
fn the_class12_with_no_summoner_skips_phase_0_and_casts_its_own_spells() {
    let (g, mut fight, table) = ia110_121(110);
    let mut out = Vec::new();
    fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
    assert_eq!(count(&fight, 1677), 0, "the buff on the summoner needs one");
    assert_eq!(count(&fight, 1676), 1, "phase 2 on itself");
}

#[test]
fn a_ia110_121_stops_when_it_has_no_ap_and_no_mp_and_no_time() {
    let (g, mut fight, table) = ia110_121(116);
    set_mp_ap(&mut fight, MONSTER, 0, 0);
    let mut out = Vec::new();
    fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
    assert!(fight.launches(MONSTER, 62).is_empty() && fight.launches(MONSTER, 68).is_empty());
}

#[test]
fn the_class4_casts_its_fourvoiement_only_with_a_foe_next_to_it() {
    let (g, mut fight, table) = ia110_121(116);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 1));
    let mut out = Vec::new();
    fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
    assert!(count(&fight, 68) >= 1, "next to the hero it casts the 68 on itself");
}

#[test]
fn the_class3_throws_a_coin_at_a_foe_it_has_not_thrown_at() {
    let (g, mut fight, table) = ia110_121(115);
    let mut out = Vec::new();
    fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
    assert!(count(&fight, 51) >= 1, "the coin throw is cast on the hero");
    assert_eq!(count(&fight, 52), 1, "phase 1 casts its own spell once");
}

#[test]
fn the_class8_casts_its_cut_on_the_foe_in_reach() {
    let (g, mut fight, table) = ia110_121(120);
    // a summoner (the hero stands in for it) lets phase 1 pass: without one the machine stops there
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().summoner = Some(1);
    let mut out = Vec::new();
    fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
    assert_eq!(count(&fight, 150), 6, "phase 3 cuts and goes back to phase 3 while the 6 AP pay");
}

#[test]
fn a_monster_off_the_lines_of_its_foe_steps_in_front_of_it_and_stops_on_the_first_cell_in_line() {
    let (g, mut fight, _table) = ia110_121(112);
    let hero = fight.fighters.iter().find(|f| f.id != MONSTER && f.life > 0).map(|f| f.id).unwrap();
    let hero_cell = fight.cell_of(hero);
    let off = along(&g, along(&g, hero_cell, 3, 3), 1, 1);
    set_cell(&mut fight, MONSTER, off);
    assert!(sight::straight_direction(&g, off, hero_cell).is_none(), "the test cell is off the lines");
    let mut out = Vec::new();
    assert!(fight.move_in_front(&g, MONSTER, hero, 8, 1, &mut out), "it walked");
    let now = fight.cell_of(MONSTER);
    assert_ne!(now, off);
    assert!(sight::straight_direction(&g, now, hero_cell).is_some(), "now in line with the foe");
}

#[test]
fn a_monster_next_to_its_foe_or_without_mp_does_not_step_in_front() {
    let (g, mut fight, _table) = ia110_121(112);
    let hero = fight.fighters.iter().find(|f| f.id != MONSTER && f.life > 0).map(|f| f.id).unwrap();
    let hero_cell = fight.cell_of(hero);
    set_cell(&mut fight, MONSTER, along(&g, hero_cell, 3, 1));
    let mut out = Vec::new();
    assert!(!fight.move_in_front(&g, MONSTER, hero, 8, 1, &mut out), "next to the foe");
    set_cell(&mut fight, MONSTER, along(&g, along(&g, hero_cell, 3, 3), 1, 1));
    set_mp_ap(&mut fight, MONSTER, 0, 6);
    assert!(!fight.move_in_front(&g, MONSTER, hero, 8, 1, &mut out), "no MP");
    assert!(out.is_empty());
}

#[test]
fn a_foe_nearer_than_the_minimum_range_makes_the_monster_back_away_to_a_cell_that_lets_it_cast() {
    let (g, mut fight, _) = ia110_121(120);
    let table = SpellTable::parse("150:1:1:3:8:0:100,4,4,0,100,1d1+0\n").unwrap().with_types("150:0\n").unwrap();
    let hero = fight.fighters.iter().find(|f| f.id != MONSTER && f.life > 0).map(|f| f.id).unwrap();
    let hero_cell = fight.cell_of(hero);
    let start = along(&g, hero_cell, 3, 2);
    set_cell(&mut fight, MONSTER, start);
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    let level = table.level(150, 1).unwrap();
    let mut out = Vec::new();
    let walked = fight.retreat_for_min_range(&g, level, MONSTER, hero, 1, &mut out);
    assert_eq!(walked, Some(true));
    assert!(g.distance(fight.cell_of(MONSTER), hero_cell) >= 3, "back at the minimum range");
    // a monster already at the range, or a spell with no minimum, does not retreat
    assert_eq!(fight.retreat_for_min_range(&g, level, MONSTER, hero, 1, &mut out), None);
}

#[test]
fn the_class4_with_no_foe_stops_the_machine_at_phase_3() {
    let (g, mut fight, table) = ia110_121(116);
    set_life(&mut fight, 1, 0);
    let mut out = Vec::new();
    fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
    assert_eq!(count(&fight, 65), 0, "no foe, no cell for the trap");
}

#[test]
fn the_classes_10_and_5_summon_in_their_summon_phase() {
    for ia in [113, 117] {
        let (g, mut fight, _) = ia110_121(ia);
        let sheet = members()[0].2.clone();
        fight.summon_sheets = [((424, 1), sheet)].into_iter().collect();
        let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        m.spells = vec![(1107, 1)];
        m.stats.add(182, 3);
        let table = SpellTable::parse("1107:1:1:0:30:0:181,424,1\n").unwrap();
        let mut out = Vec::new();
        fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
        let summons = fight.fighters.iter().filter(|f| f.summoner == Some(MONSTER) && f.life > 0).count();
        assert!(summons >= 1, "IA {ia} summons in its summon phase");
    }
}
