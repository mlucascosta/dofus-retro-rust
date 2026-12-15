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
fn the_class9_casts_its_far_shot_on_itself_with_no_summoner_then_repeats_its_arrow_with_the_ap_left() {
    let (g, mut fight, table) = ia110_121(121);
    let mut out = Vec::new();
    fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
    assert_eq!(count(&fight, 172), 1, "phase 0: the far shot on itself, once");
    // phase 1 reads the summoner and is left out; phase 2 casts the slowing arrow and sends the machine back to phase 2
    // (next phase 1 plus one), so it repeats while the AP pay: 1 AP for the far shot and 5 for the arrows
    assert_eq!(count(&fight, 177), 5, "the slowing arrow on the foe, repeated with the AP left");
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
    let mut out = Vec::new();
    fight.ia110_121_turn(&g, &table, MONSTER, 1, &mut out);
    assert_eq!(count(&fight, 150), 6, "phase 3 cuts and goes back to phase 3 while the 6 AP pay");
}
