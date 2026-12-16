//! Tests of the changes the worn class pieces make to the spells (spec 50, T227).

use super::*;
use crate::fight::test_support::*;

/// Spell 141 level 1: neutral damage of 10, 3 AP, range 1 to 2, sight not needed, no limits; `extra` is the
/// `feiticos-alvos` line of the level (area, targets and the limits).
fn level(extra: &str) -> (SpellTable, [Starting; 1]) {
    let table = SpellTable::parse("141:1:3:1:2:0:100,10,10\n")
        .unwrap()
        .with_criticals("141:1:2:0:0:0:-:-:100,50,50\n")
        .unwrap()
        .with_targets(&format!("141:1:Pa:0{extra}\n"))
        .unwrap();
    (table, [Starting { spell: 141, level: 1, place: 1 }])
}

/// A fight where the character, holding the change `(effect, value)` for spell 141 when it is given, has a foe at `distance`
/// cells on the same line.
fn fight_with(change: Option<(u32, i64)>, distance: i32) -> (Grid, Fight) {
    let g = grid();
    let class_mods = change.map(|(effect, value)| ClassMod { spell: 141, effect, value }).into_iter().collect();
    let hero = Hero { class_mods, ..hero() };
    let mut fight = Fight::new(&g, 1, 200, 150, hero, &members(), &cells()).unwrap();
    fight.set_ready(1, true);
    let mut at = 200;
    for _ in 0..distance {
        at = g.neighbor(at, 3, true);
    }
    set_cell(&mut fight, MONSTER, at);
    (g, fight)
}

fn cast(fight: &mut Fight, g: &Grid, table: &SpellTable, known: &[Starting], cell: i32) -> Vec<ServerMessage> {
    fight.cast(1, g, 141, cell, table, known)
}

fn cell_of_foe(fight: &Fight) -> i32 {
    fight.cell_of(MONSTER)
}

#[test]
fn a_cost_change_takes_ap_off_the_cast_and_the_check() {
    let (table, known) = level("");
    let (g, mut plain) = fight_with(None, 1);
    let cell = cell_of_foe(&plain);
    cast(&mut plain, &g, &table, &known, cell);
    assert_eq!(plain.fighters[0].ap, 6 - 3);
    let (g, mut cheaper) = fight_with(Some((CLASS_AP, 1)), 1);
    let cell = cell_of_foe(&cheaper);
    let out = cast(&mut cheaper, &g, &table, &known, cell);
    assert_eq!(cheaper.fighters[0].ap, 6 - 2, "the spell costs 2");
    assert!(
        out.iter().any(
            |m| matches!(m, ServerMessage::GameAction { kind: 102, fields, .. } if fields.contains(&"1,-2".to_owned()))
        ),
        "{out:?}"
    );
    // with two AP the cheaper spell can be cast and the plain one is refused for the AP
    for (change, allowed) in [(None, false), (Some((CLASS_AP, 1)), true)] {
        let (g, mut fight) = fight_with(change, 1);
        fight.fighters[0].ap = 2;
        let cell = cell_of_foe(&fight);
        let before = life_of(&fight, MONSTER);
        cast(&mut fight, &g, &table, &known, cell);
        assert_eq!(life_of(&fight, MONSTER) < before, allowed, "{change:?}");
    }
}

#[test]
fn a_range_change_lets_the_spell_reach_one_cell_farther() {
    let (table, known) = level("");
    for (change, hit) in [(None, false), (Some((CLASS_RANGE, 1)), true)] {
        let (g, mut fight) = fight_with(change, 3);
        let cell = cell_of_foe(&fight);
        let before = life_of(&fight, MONSTER);
        cast(&mut fight, &g, &table, &known, cell);
        assert_eq!(life_of(&fight, MONSTER) < before, hit, "range 2 plus {change:?} against a foe 3 cells away");
    }
}

#[test]
fn a_range_change_of_the_spell_does_not_move_the_range_of_another_one() {
    let (table, known) = level("");
    let g = grid();
    let mods = vec![ClassMod { spell: 142, effect: CLASS_RANGE, value: 5 }];
    let mut fight = Fight::new(&g, 1, 200, 150, Hero { class_mods: mods, ..hero() }, &members(), &cells()).unwrap();
    fight.set_ready(1, true);
    let mut at = 200;
    for _ in 0..3 {
        at = g.neighbor(at, 3, true);
    }
    set_cell(&mut fight, MONSTER, at);
    let before = life_of(&fight, MONSTER);
    cast(&mut fight, &g, &table, &known, at);
    assert_eq!(life_of(&fight, MONSTER), before, "out of reach: the change is for another spell");
}

#[test]
fn a_damage_change_adds_to_the_roll_and_to_the_critical_roll() {
    let (table, known) = level("");
    let hit = |change: Option<(u32, i64)>| {
        let (g, mut fight) = fight_with(change, 1);
        let cell = cell_of_foe(&fight);
        let before = life_of(&fight, MONSTER);
        cast(&mut fight, &g, &table, &known, cell);
        before - life_of(&fight, MONSTER)
    };
    assert_eq!(hit(None), 10);
    assert_eq!(hit(Some((CLASS_DAMAGE, 7))), 17, "7 more damage");
    assert_eq!(hit(Some((CLASS_HEAL, 7))), 10, "the heal change leaves a damage spell as it is");
    let level = SpellTable::parse("141:1:3:1:2:0:100,10,10\n").unwrap().level(141, 1).unwrap().clone();
    let (_, fight) = fight_with(Some((CLASS_DAMAGE, 7)), 1);
    let changed = fight.modified_level(1, 141, &level);
    assert_eq!((changed.effects[0].min, changed.effects[0].max), (17, 17));
    let mut with_critical = level;
    with_critical.outcome.critical_effects = vec![Effect::new(100, 50, 50)];
    let changed = fight.modified_level(1, 141, &with_critical);
    assert_eq!(changed.outcome.critical_effects[0].min, 57, "the critical roll too");
}

#[test]
fn a_cooldown_change_shortens_the_wait_and_a_per_turn_change_allows_another_cast() {
    let (table, known) = level(":0:0:1:0:2:0");
    let (g, mut plain) = fight_with(None, 1);
    let cell = cell_of_foe(&plain);
    cast(&mut plain, &g, &table, &known, cell);
    assert!(plain.on_cooldown(1, 141), "a wait of 2 turns");
    assert_eq!(plain.launches(1, 141)[0].cooldown, 2);
    let (g, mut shorter) = fight_with(Some((CLASS_COOLDOWN, 1)), 1);
    let cell = cell_of_foe(&shorter);
    cast(&mut shorter, &g, &table, &known, cell);
    assert_eq!(shorter.launches(1, 141)[0].cooldown, 1, "the wait is one turn less");
    // one cast per turn: the second is refused, unless the piece gives another one (and the wait is gone)
    let (table, known) = level(":0:0:1:0:0:0");
    let (g, mut once) = fight_with(None, 1);
    let cell = cell_of_foe(&once);
    cast(&mut once, &g, &table, &known, cell);
    cast(&mut once, &g, &table, &known, cell);
    assert_eq!(once.launches(1, 141).len(), 1);
    let (g, mut twice) = fight_with(Some((CLASS_PER_TURN, 1)), 1);
    let cell = cell_of_foe(&twice);
    cast(&mut twice, &g, &table, &known, cell);
    cast(&mut twice, &g, &table, &known, cell);
    assert_eq!(twice.launches(1, 141).len(), 2, "two casts a turn");
}

#[test]
fn a_critical_change_raises_the_chance_of_a_critical() {
    // the rate is 1 in 40; the change takes 25 off the rate before the agility (20 agility: 15 is at most the rate of 2)
    let (g, plain) = fight_with(None, 1);
    let (_, changed) = fight_with(Some((CLASS_CRITICAL, 25)), 1);
    let outcome = spells::Outcome { critical_rate: 40, ..Default::default() };
    let crits = |fight: &Fight| (0..2000u64).filter(|n| fight.critical_hit(1, 141, &outcome, *n * 7919)).count();
    let (a, b) = (crits(&plain), crits(&changed));
    assert!(b > 2 * a, "{b} critical hits against {a}");
    let _ = g;
}

#[test]
fn a_sight_change_casts_through_what_blocks_the_sight() {
    let g = grid();
    let table = SpellTable::parse("141:1:3:1:4:1:100,10,10\n").unwrap().with_targets("141:1:Pa:0\n").unwrap();
    let known = [Starting { spell: 141, level: 1, place: 1 }];
    let blocked = |change: Option<(u32, i64)>| {
        let (_, mut fight) = fight_with(change, 3);
        let mut hole = g.clone();
        hole.cells.iter_mut().for_each(|c| c.free_sight = true);
        // a wall on the cell between the caster and the foe
        let wall = g.neighbor(200, 3, true);
        hole.cells[wall as usize].free_sight = false;
        let cell = cell_of_foe(&fight);
        let before = life_of(&fight, MONSTER);
        fight.cast(1, &hole, 141, cell, &table, &known);
        life_of(&fight, MONSTER) == before
    };
    assert!(blocked(None), "the wall blocks the sight");
    assert!(!blocked(Some((CLASS_SIGHT, 1))), "the piece lets the spell through");
}
