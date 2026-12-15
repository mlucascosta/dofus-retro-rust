//! Tests of the IA 17 monster (IA 17), spec 44 §93.

use super::*;
use crate::fight::test_support::*;

const BOND: u32 = 1118;
const CLOSE: u32 = 1115;
const FAR: u32 = 1116;
const SUMMON: u32 = 1074;
const SELF_SUMMON: u32 = 1075;

fn table() -> SpellTable {
    SpellTable::parse(
        "1118:1:1:1:8:0:4,8,-1\n\
         1115:1:2:1:1:1:100,4,4,0,100,1d1+0\n\
         1116:1:2:1:6:0:100,4,4,0,100,1d1+0\n\
         1074:1:1:4:4:0:181,39:40,1:2\n\
         1075:1:1:0:0:0:181,39:40,1:2\n",
    )
    .unwrap()
    .with_types("1118:0\n1115:0\n1116:0\n1074:1\n1075:1\n")
    .unwrap()
}

/// The IA 17 monster with `spells` on `cell`, the other monster out of the fight, `mp` MP and 6 AP.
fn monster(cell: i32, spells: &[u32], mp: i64) -> (Grid, Fight, SpellTable) {
    let (g, mut fight) = started();
    set_life(&mut fight, MONSTER - 1, 0);
    set_cell(&mut fight, MONSTER, cell);
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.ia = ia17::IA_17;
    m.spells = spells.iter().map(|&s| (s, 1)).collect();
    m.stats.add(182, 1);
    m.max_ap = 6;
    set_mp_ap(&mut fight, MONSTER, mp, 6);
    (g, fight, table())
}

fn at_distance(g: &Grid, d: i32) -> i32 {
    cells().into_iter().find(|&c| g.distance(200, c) == d && g.neighbor(c, 5, false) >= 0).unwrap()
}

fn casts(fight: &Fight, spell: u32) -> usize {
    fight.launches(MONSTER, spell).len()
}

#[test]
fn the_lists_follow_the_effects_and_the_reach() {
    let (_, fight, table) = monster(300, &[BOND, CLOSE, FAR, SUMMON], 3);
    let lists = fight.ia17_lists(&table, MONSTER);
    assert_eq!(lists.summons, vec![(SUMMON, 1)]);
    assert_eq!(lists.close, vec![(CLOSE, 1)], "no teleport, reach under 3");
    assert_eq!(lists.far, vec![(FAR, 1)], "a teleport is left out, a reach of 1 is too short");
    assert_eq!(lists.bond, Some(((BOND, 1), false)));
}

#[test]
fn the_monster_far_from_the_foe_walks_round_it() {
    let g = grid();
    let far = at_distance(&g, 6);
    let (g, mut fight, table) = monster(far, &[CLOSE], 3);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(g.distance(fight.cell_of(MONSTER), 200) < 6, "it came nearer");
}

#[test]
fn with_no_mp_the_monster_leaps_to_a_free_cell_next_to_the_foe() {
    let g = grid();
    let far = at_distance(&g, 5);
    let (g, mut fight, table) = monster(far, &[BOND, CLOSE], 0);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert_eq!(casts(&fight, BOND), 1, "the leap was cast");
    assert_eq!(fight.cell_of(MONSTER), g.neighbor(200, 5, false), "it landed on the first free cell next to the foe");
}

#[test]
fn a_foe_within_two_cells_gets_the_close_attack_and_no_leap() {
    let g = grid();
    let (g, mut fight, table) = monster(next_to(&g, 200), &[BOND, CLOSE, FAR], 0);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(casts(&fight, CLOSE) >= 1, "the close attack was cast");
    assert_eq!(casts(&fight, BOND), 0);
    assert_eq!(casts(&fight, FAR), 0);
}

#[test]
fn a_foe_out_of_reach_two_gets_the_far_attack_when_there_is_no_leap() {
    let g = grid();
    let (g, mut fight, table) = monster(at_distance(&g, 4), &[CLOSE, FAR], 0);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(casts(&fight, FAR) >= 1, "the far attack was cast");
    assert_eq!(casts(&fight, CLOSE), 0);
}

#[test]
fn a_summon_spell_that_cannot_reach_its_own_cell_is_never_cast() {
    let g = grid();
    let (g, mut fight, table) = monster(at_distance(&g, 4), &[SUMMON], 0);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert_eq!(casts(&fight, SUMMON), 0, "the game never finds a farther cell for it");
}

#[test]
fn a_summon_spell_with_reach_zero_is_cast_on_its_own_cell_first() {
    let g = grid();
    let (g, mut fight, table) = monster(at_distance(&g, 4), &[SELF_SUMMON, FAR], 0);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert!(casts(&fight, SELF_SUMMON) >= 1);
}

#[test]
fn the_foe_search_prefers_a_foe_to_a_summon_and_takes_the_last_of_a_tie() {
    let g = grid();
    let (g, mut fight, _) = monster(at_distance(&g, 2), &[CLOSE], 0);
    assert_eq!(fight.foe_within(&g, MONSTER, 0, 2), Some(1));
    // a summon of the hero nearer than the hero itself is taken only when no foe is left
    let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER - 1).unwrap();
    f.life = 10;
    f.team = 0;
    f.summoner = Some(1);
    let beside = next_to(&g, fight.cell_of(MONSTER));
    set_cell(&mut fight, MONSTER - 1, beside);
    assert_eq!(fight.foe_within(&g, MONSTER, 0, 2), Some(1), "the hero, not its summon");
    set_life(&mut fight, 1, 0);
    assert_eq!(fight.foe_within(&g, MONSTER, 0, 2), Some(MONSTER - 1), "the summon when it is all there is");
}

#[test]
fn with_no_foe_alive_the_monster_does_nothing() {
    let g = grid();
    let (g, mut fight, table) = monster(next_to(&g, 200), &[CLOSE, BOND], 3);
    set_life(&mut fight, 1, 0);
    fight.monster_turn(&g, &table, MONSTER, &mut Vec::new());
    assert_eq!(casts(&fight, CLOSE) + casts(&fight, BOND), 0);
}
