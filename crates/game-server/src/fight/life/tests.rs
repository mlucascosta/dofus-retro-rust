//! Tests of the damage effects outside 91 to 100 (spec 43 R15).

use super::*;
use crate::fight::test_support::*;

fn fight_with(line: &str) -> (Grid, Fight, SpellTable, [Starting; 1]) {
    let table = SpellTable::parse(&format!("8:1:2:1:5:0:{line}\n")).unwrap().with_targets("8:1:Pa:0\n").unwrap();
    let (g, mut fight) = started();
    set_cell(&mut fight, MONSTER, next_to(&g, 200));
    (g, fight, table, [Starting { spell: 8, level: 1, place: 1 }])
}

fn set_max(fight: &mut Fight, id: i64, life: i64) {
    let f = fight.fighters.iter_mut().find(|f| f.id == id).unwrap();
    f.life = life;
    f.max_life = f.max_life.max(life);
}

fn dmg_texts(out: &[ServerMessage]) -> Vec<String> {
    out.iter()
        .filter_map(|m| match m {
            ServerMessage::GameAction { kind: 100, fields, .. } => Some(fields[1..].join(";")),
            _ => None,
        })
        .collect()
}

#[test]
fn the_percent_damage_is_a_hundredth_of_the_casters_life_times_the_jet_less_resistances() {
    let (g, mut fight, table, known) = fight_with("89,0,0,0,0,1d1+9");
    set_max(&mut fight, 1, 250);
    let before = life_of(&fight, MONSTER);
    // life 250 / 100 = 2 (integer), times 10 = 20
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(before - life_of(&fight, MONSTER), 20, "{out:?}");
    assert_eq!(dmg_texts(&out), vec![format!("{MONSTER},-20")]);
    // a fixed neutral resistance of 5 and 50% (21 of 20 left -> 15 / 100 = 0 then truncated)
    let (g, mut fight, table, known) = fight_with("89,0,0,0,0,1d1+9");
    set_max(&mut fight, 1, 1000);
    fight.add_buff(MONSTER, MONSTER, 241, 5, 3, 9);
    set_max(&mut fight, MONSTER, 500);
    let before = life_of(&fight, MONSTER);
    fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(before - life_of(&fight, MONSTER), 95, "100 less 5 fixed, and 95 / 100 = 0 percent steps");
}

#[test]
fn the_671_damage_writes_the_neutral_element_and_the_percent_resistance_works_on_the_hundreds() {
    let (g, mut fight, table, known) = fight_with("671,0,0,0,0,1d1+99");
    set_max(&mut fight, 1, 300);
    fight.add_buff(MONSTER, MONSTER, 214, 50, 3, 9);
    let before = life_of(&fight, MONSTER);
    // 300 / 100 * 100 = 300, then 300 / 100 = 3 hundreds * 50 = 150 off
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    let taken = before - life_of(&fight, MONSTER);
    assert_eq!(taken, before.min(150), "{out:?}");
    assert_eq!(dmg_texts(&out), vec![format!("{MONSTER},-{taken},0")]);
}

#[test]
fn the_percent_damage_fires_the_reacting_buffs_of_the_target() {
    let (g, mut fight, table, known) = fight_with("88,0,0,0,0,1d1+9");
    set_max(&mut fight, 1, 400);
    // the effect 79 with a chance of 0 multiplies the damage by 2
    let line = Effect { third: 0, turns: 3, ..Effect::new(79, 2, 3) };
    fight.put_reacting(1, MONSTER, &line, 9);
    let before = life_of(&fight, MONSTER);
    fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(before - life_of(&fight, MONSTER), before.min(80), "40 doubled");
}

#[test]
fn the_gift_of_life_hurts_the_caster_once_and_heals_every_target_with_the_whole_value() {
    let (g, mut fight, table, known) = fight_with("90,0,0,0,0,1d1+9");
    set_max(&mut fight, 1, 200);
    set_life(&mut fight, 1, 200);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().max_life = 100;
    set_life(&mut fight, MONSTER, 50);
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    // value 10 * (200 / 100) = 20
    assert_eq!(life_of(&fight, MONSTER), 70, "{out:?}");
    let t = dmg_texts(&out);
    assert!(t.contains(&"1,-20,0".to_string()) && t.contains(&format!("{MONSTER},+20")), "{t:?}");
}

#[test]
fn the_gift_of_life_acts_even_when_nobody_is_in_the_area() {
    let (g, mut fight, table, known) = fight_with("90,0,0,0,0,1d1+9");
    set_max(&mut fight, 1, 200);
    let far = along(&g, 200, 3, 2);
    let out = fight.cast(1, &g, 8, far, &table, &known);
    assert!(dmg_texts(&out).contains(&"1,-20,0".to_string()), "{out:?}");
}

#[test]
fn the_damage_to_the_caster_is_neutral_fixed_and_acts_once() {
    let (g, mut fight, table, known) = fight_with("109,7,7");
    let before = life_of(&fight, 1);
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(before - life_of(&fight, 1), 7, "{out:?}");
    assert_eq!(dmg_texts(&out), vec!["1,-7,0".to_string()]);
}

#[test]
fn the_life_steal_82_takes_neutral_damage_and_gives_half_back() {
    let (g, mut fight, table, known) = fight_with("82,10,10");
    set_max(&mut fight, 1, 100);
    set_life(&mut fight, 1, 90);
    let before = life_of(&fight, MONSTER);
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(before - life_of(&fight, MONSTER), 10, "{out:?}");
    assert_eq!(life_of(&fight, 1), 95);
}

#[test]
fn the_steal_82_rolls_before_the_spell_return_and_the_percent_rolls_after() {
    // the monster has 782 (the maximum) and sends the spell back; the caster has 781 (the minimum).
    // Effect 82 rolls on the monster, before the return, so the roll is 10: the caster loses 10 and gains 5 back.
    let (g, mut fight, table, known) = fight_with("82,1,10,0,0,1d10+0");
    set_max(&mut fight, 1, 200);
    fight.add_buff(MONSTER, MONSTER, 782, 0, 3, 9);
    fight.add_buff(MONSTER, MONSTER, 106, 3, 3, 9);
    fight.add_buff(1, 1, 781, 0, 3, 9);
    let monster = life_of(&fight, MONSTER);
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(life_of(&fight, 1), 195, "{out:?}");
    assert_eq!(life_of(&fight, MONSTER), monster, "the damage went back to the caster");
    // Effects 85 to 89 roll after the return, on the caster, so 781 gives the minimum: 200 / 100 * 1 = 2.
    let (g, mut fight, table, known) = fight_with("85,1,10,0,0,1d10+0");
    set_max(&mut fight, 1, 200);
    fight.add_buff(MONSTER, MONSTER, 782, 0, 3, 9);
    fight.add_buff(MONSTER, MONSTER, 106, 3, 3, 9);
    fight.add_buff(1, 1, 781, 0, 3, 9);
    let monster = life_of(&fight, MONSTER);
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(life_of(&fight, 1), 198, "{out:?}");
    assert_eq!(life_of(&fight, MONSTER), monster);
}

#[test]
fn the_punishment_hurts_most_with_half_the_life_and_not_at_all_with_all_of_it() {
    // 672 draws 50 (1d1+49): half of the base maximum life of 1000 at the top rate
    let (g, mut fight, table, known) = fight_with("672,0,0,0,0,1d1+49");
    {
        let f = fight.fighters.iter_mut().find(|f| f.id == 1).unwrap();
        f.max_life = 1000;
        f.life = 500;
    }
    set_max(&mut fight, MONSTER, 800);
    let before = life_of(&fight, MONSTER);
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(before - life_of(&fight, MONSTER), 500, "{out:?}");
    assert_eq!(dmg_texts(&out), vec![format!("{MONSTER},-500,0")]);
    // with the life full the rate is 0
    let (g, mut fight, table, known) = fight_with("672,0,0,0,0,1d1+49");
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().max_life = 1000;
    set_max(&mut fight, 1, 1000);
    set_max(&mut fight, MONSTER, 800);
    let before = life_of(&fight, MONSTER);
    fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(before, life_of(&fight, MONSTER));
}

#[test]
fn the_punishment_takes_the_neutral_resistance_and_the_reduction_but_no_armour() {
    let (g, mut fight, table, known) = fight_with("672,0,0,0,0,1d1+49");
    {
        let f = fight.fighters.iter_mut().find(|f| f.id == 1).unwrap();
        f.max_life = 1000;
        f.life = 500;
    }
    set_max(&mut fight, MONSTER, 800);
    fight.add_buff(MONSTER, MONSTER, 214, 50, 3, 9);
    fight.add_buff(MONSTER, MONSTER, 105, 30, 3, 9);
    let before = life_of(&fight, MONSTER);
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    // 500 less 50% = 250, less 30 = 220
    assert_eq!(before - life_of(&fight, MONSTER), 220, "{out:?}");
    assert!(out.iter().any(
        |m| matches!(m, ServerMessage::GameAction { kind: 105, fields, .. } if fields[1] == format!("{MONSTER},30"))
    ));
}

#[test]
fn the_punishment_grows_when_the_neutral_resistance_is_negative() {
    // 672 draws 50: half of the base maximum life of 1000 is 500 before resistance
    let (g, mut fight, table, known) = fight_with("672,0,0,0,0,1d1+49");
    {
        let f = fight.fighters.iter_mut().find(|f| f.id == 1).unwrap();
        f.max_life = 1000;
        f.life = 500;
    }
    set_max(&mut fight, MONSTER, 800);
    fight.add_buff(MONSTER, MONSTER, 214, -50, 3, 9);
    let before = life_of(&fight, MONSTER);
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    // 500 plus 50% = 750
    assert_eq!(before - life_of(&fight, MONSTER), 750, "{out:?}");
    assert_eq!(dmg_texts(&out), vec![format!("{MONSTER},-750,0")]);
    // -2 is not below the line, so the damage stays 500
    let (g, mut fight, table, known) = fight_with("672,0,0,0,0,1d1+49");
    {
        let f = fight.fighters.iter_mut().find(|f| f.id == 1).unwrap();
        f.max_life = 1000;
        f.life = 500;
    }
    set_max(&mut fight, MONSTER, 800);
    fight.add_buff(MONSTER, MONSTER, 214, -2, 3, 9);
    let before = life_of(&fight, MONSTER);
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(before - life_of(&fight, MONSTER), 500, "{out:?}");
}

#[test]
fn the_base_maximum_life_gives_back_the_erosion_and_leaves_the_vitality_out() {
    let (_, mut fight) = started();
    {
        let f = fight.fighters.iter_mut().find(|f| f.id == 1).unwrap();
        f.max_life = 1000;
        f.life = 1000;
    }
    fight.take_life(1, 200);
    assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().max_life, 980);
    assert_eq!(fight.base_max_life(1), 1000);
    fight.add_buff(1, 1, 125, 100, 3, 9);
    assert_eq!(fight.base_max_life(1), 1000, "a vitality buff is not part of the base");
}

const OTHER: i64 = MONSTER - 1;

fn kinds_of(out: &[ServerMessage], kind: i32) -> Vec<Vec<String>> {
    out.iter()
        .filter_map(|m| match m {
            ServerMessage::GameAction { kind: k, fields, .. } if *k == kind => Some(fields.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_sacrifice_trades_cells_and_gives_the_damage_to_the_one_that_put_it() {
    let (g, mut fight, table, known) = fight_with("100,10,10,0,0,1d1+9");
    let far = along(&g, 200, 3, 3);
    set_cell(&mut fight, OTHER, far);
    fight.add_buff(MONSTER, OTHER, 765, 0, 3, 9);
    let (mine, theirs) = (life_of(&fight, MONSTER), life_of(&fight, OTHER));
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(life_of(&fight, MONSTER), mine, "{out:?}");
    assert!(life_of(&fight, OTHER) < theirs);
    assert_eq!((fight.cell_of(MONSTER), fight.cell_of(OTHER)), (far, next_to(&g, 200)));
    let trades: Vec<String> = kinds_of(&out, 4).iter().map(|f| f[1].clone()).collect();
    assert_eq!(trades, vec![format!("{MONSTER},{far}"), format!("{OTHER},{}", next_to(&g, 200))]);
}

#[test]
fn a_dead_sacrificer_or_a_carrying_link_does_not_trade() {
    let (g, mut fight, table, known) = fight_with("100,10,10,0,0,1d1+9");
    set_cell(&mut fight, OTHER, along(&g, 200, 3, 3));
    fight.add_buff(MONSTER, OTHER, 765, 0, 3, 9);
    set_life(&mut fight, OTHER, 0);
    let mine = life_of(&fight, MONSTER);
    fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert!(life_of(&fight, MONSTER) < mine, "the buff of a dead sacrificer does nothing");
    // a carry link: the target changes, the cells do not
    let (g, mut fight, table, known) = fight_with("100,10,10,0,0,1d1+9");
    let far = along(&g, 200, 3, 3);
    set_cell(&mut fight, OTHER, far);
    fight.add_buff(MONSTER, OTHER, 765, 0, 3, 9);
    fight.fighters.iter_mut().find(|f| f.id == OTHER).unwrap().carrying = Some(-2999);
    let theirs = life_of(&fight, OTHER);
    fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert!(life_of(&fight, OTHER) < theirs);
    assert_eq!((fight.cell_of(MONSTER), fight.cell_of(OTHER)), (next_to(&g, 200), far));
}

#[test]
fn the_return_of_spell_sends_the_damage_back_to_the_caster_when_its_level_is_enough() {
    let (g, mut fight, table, known) = fight_with("100,10,10,0,0,1d1+9");
    fight.add_buff(MONSTER, MONSTER, 106, 3, 3, 9);
    let (mine, hero) = (life_of(&fight, MONSTER), life_of(&fight, 1));
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert_eq!(life_of(&fight, MONSTER), mine, "{out:?}");
    assert!(life_of(&fight, 1) < hero);
    assert_eq!(kinds_of(&out, 106), vec![vec![MONSTER.to_string(), format!("{MONSTER},1")]]);
    // a buff of 0 does not reach the level 1 of the cast
    let (g, mut fight, table, known) = fight_with("100,10,10,0,0,1d1+9");
    fight.add_buff(MONSTER, MONSTER, 106, 0, 3, 9);
    let mine = life_of(&fight, MONSTER);
    let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    assert!(life_of(&fight, MONSTER) < mine && kinds_of(&out, 106).is_empty());
    // the spells of poison are never sent back
    let (_, mut fight) = started();
    fight.add_buff(MONSTER, MONSTER, 106, 9, 3, 9);
    assert_eq!(fight.redirect_target(1, MONSTER, 66, true, 1).0, MONSTER);
    assert_eq!(fight.redirect_target(1, MONSTER, 67, true, 1).0, 1);
    assert_eq!(fight.redirect_target(1, MONSTER, 67, false, 1).0, MONSTER, "a branch without the return");
}

#[test]
fn the_life_effects_with_turns_put_a_buff_and_only_the_89_acts_at_the_start_of_the_turn() {
    for (id, on_caster) in [(82, false), (85, false), (88, false), (90, false), (109, true), (671, true)] {
        let (g, mut fight, table, known) = fight_with(&format!("{id},0,0,3,0,1d1+9"));
        set_max(&mut fight, 1, 250);
        let (mine, theirs) = (life_of(&fight, 1), life_of(&fight, MONSTER));
        let out = fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
        assert_eq!((life_of(&fight, 1), life_of(&fight, MONSTER)), (mine, theirs), "{id}: no damage now");
        let holder = if on_caster { 1 } else { MONSTER };
        let held: Vec<(u32, i64)> = fight
            .fighters
            .iter()
            .find(|f| f.id == holder)
            .unwrap()
            .buffs
            .iter()
            .filter(|b| b.effect == id)
            .map(|b| (b.effect, b.value))
            .collect();
        assert_eq!(held, vec![(id, 0)], "{id} {out:?}");
        assert_eq!(out.iter().filter(|m| matches!(m, ServerMessage::FightBuff(_))).count(), 1, "{id}");
        let mut turn = Vec::new();
        fight.begin_turn_effects(&g, holder, &mut turn);
        assert!(turn.is_empty(), "{id}: the buff stays still");
    }
    let (g, mut fight, table, known) = fight_with("89,0,0,3,0,1d1+9");
    set_max(&mut fight, 1, 250);
    fight.cast(1, &g, 8, next_to(&g, 200), &table, &known);
    let before = life_of(&fight, MONSTER);
    let mut turn = Vec::new();
    fight.begin_turn_effects(&g, MONSTER, &mut turn);
    assert_eq!(before - life_of(&fight, MONSTER), 20, "250 / 100 = 2 times 10, at the start of the turn: {turn:?}");
}

/// A buff that acts at the start of the turn keeps the level of the spell that put it, and the return of spell
/// compares against that level (spec 43 R18). A sum under the level leaves the damage on the holder.
#[test]
fn a_turn_start_buff_keeps_the_spell_level_for_the_return_of_spell() {
    for id in [89, 96] {
        let (lost_caster, lost_holder, out, stored) = turn_start_return(id, 4);
        assert_eq!(stored, 5, "{id} keeps the level 5 of the cast");
        assert_eq!(lost_caster, 0, "{id} of level 5 is not sent back by a return of 4: {out:?}");
        assert!(lost_holder > 0, "{id} still hits the holder");
        assert!(kinds_of(&out, 106).is_empty(), "{id}");
        let (lost_caster, lost_holder, out, _) = turn_start_return(id, 5);
        assert!(lost_caster > 0, "{id} of level 5 is sent back by a return of 5: {out:?}");
        assert_eq!(lost_holder, 0, "{id}");
        assert_eq!(kinds_of(&out, 106), vec![vec![MONSTER.to_string(), format!("{MONSTER},1")]]);
    }
}

/// Casts spell 8 at level 5, the line `id` with 3 turns, then the return of spell of value `ret` on the monster,
/// and plays the monster's turn-start effects. Returns the life the caster lost, the life the monster lost, the
/// messages and the level the buff kept.
fn turn_start_return(id: u32, ret: i64) -> (i64, i64, Vec<ServerMessage>, u8) {
    let line = format!("{id},0,0,3,0,1d1+9");
    let table = SpellTable::parse(&format!("8:5:2:1:5:0:{line}\n")).unwrap().with_targets("8:5:Pa:0\n").unwrap();
    let (g, mut fight) = started();
    set_cell(&mut fight, MONSTER, next_to(&g, 200));
    set_max(&mut fight, 1, 250);
    set_max(&mut fight, MONSTER, 250);
    fight.cast(1, &g, 8, next_to(&g, 200), &table, &[Starting { spell: 8, level: 5, place: 1 }]);
    let stored = fight
        .fighters
        .iter()
        .find(|f| f.id == MONSTER)
        .unwrap()
        .buffs
        .iter()
        .find(|b| b.effect == id)
        .map(|b| b.spell_level)
        .unwrap();
    fight.add_buff(MONSTER, MONSTER, 106, ret, 3, 9);
    let (caster, holder) = (life_of(&fight, 1), life_of(&fight, MONSTER));
    let mut out = Vec::new();
    fight.begin_turn_effects(&g, MONSTER, &mut out);
    (caster - life_of(&fight, 1), holder - life_of(&fight, MONSTER), out, stored)
}
