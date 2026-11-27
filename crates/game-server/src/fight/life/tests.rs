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
