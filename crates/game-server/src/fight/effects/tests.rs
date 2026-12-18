//! Tests of the effects module of the fight.

use super::*;
use crate::fight::test_support::*;

use retro_game::grid::Grid;

#[test]
fn a_critical_cast_sends_300_then_301_and_applies_the_critical_effects() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, c1);
    let table = critical_table(0, "-");
    let (mut criticals, mut normals) = (0, 0);
    for _ in 0..40 {
        fight.fighters[0].ap = 6;
        set_life(&mut fight, MONSTER, 50);
        let out = cast_7(&mut fight, &g, &table, c1);
        let critical = out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. }));
        let lost = 50 - life_of(&fight, MONSTER);
        assert_eq!(lost, if critical { 10 } else { 4 }, "the critical effect replaces the normal one");
        if critical {
            criticals += 1;
            assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300, .. })), "GA;300 first");
        } else {
            normals += 1;
        }
    }
    assert!(criticals > 0 && normals > 0, "{criticals} criticals and {normals} normal casts of 40");
}

#[test]
fn a_cast_sends_the_sprite_and_the_infos_of_its_level() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, c1);
    fight.fighters[0].ap = 6;
    let out = cast_7(&mut fight, &g, &critical_table(77, "two words"), c1);
    let text = format!("7,{c1},77,1,two words");
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300, fields, .. } if fields[1] == text)));
}

#[test]
fn the_caster_critical_bonus_lowers_the_rate_and_raises_the_criticals() {
    let count = |bonus: i64| {
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, c1);
        if bonus != 0 {
            fight.add_buff(1, 1, crate::items::effect::CRITICAL, bonus, 5, 900);
        }
        let table =
            SpellTable::parse("7:1:3:1:3:0:100,4,4\n").unwrap().with_criticals("7:1:10:0:0:0:-:-:100,10,10\n").unwrap();
        let mut criticals = 0;
        for _ in 0..200 {
            fight.fighters[0].ap = 6;
            set_life(&mut fight, MONSTER, 50_000);
            let out = cast_7(&mut fight, &g, &table, c1);
            criticals += out.iter().filter(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. })).count();
        }
        criticals
    };
    // the rate is 10 without the bonus (12 after the agility divisor), 2 with 8 of bonus (half of the casts)
    let (plain, bonus) = (count(0), count(8));
    assert!(bonus > plain + 50, "{bonus} criticals with the bonus, {plain} without, of 200 each");
}

#[test]
fn without_a_critical_rate_no_cast_is_critical() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, c1);
    for _ in 0..20 {
        fight.fighters[0].ap = 6;
        let out = cast_7(&mut fight, &g, &launch_table((1, 3), 0, "0:0:0:0:0"), c1);
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. })));
    }
}

#[test]
fn a_failure_draw_is_one_in_the_rate_and_never_with_a_rate_of_zero() {
    assert!(!one_in(7, 0));
    assert!(one_in(7, 1), "a rate of 1 always fails");
    let hits = (0..4000u64).filter(|&s| one_in(s.wrapping_mul(0x2545_F491), 4)).count();
    assert!((800..1200).contains(&hits), "{hits} of 4000 with a rate of 4");
}

#[test]
fn a_failure_rate_of_zero_never_fails_and_the_cast_applies() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, c1);
    fight.fighters[0].ap = 6;
    let out = cast_7(&mut fight, &g, &failing_table(0, 1), c1);
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300, .. })));
    assert!(life_of(&fight, MONSTER) < 50, "the damage applies");
    assert_eq!(fight.launches(1, 7).len(), 1, "a cast writes its launch record");
}

#[test]
fn a_line_spell_needs_a_diagonal_and_is_refused_with_1173_off_it() {
    let (g, mut fight) = started();
    let table = launch_table((1, 3), 0, "1:0:0:0:0");
    let me = fight.cell_of(1);
    let off = g.neighbor(g.neighbor(me, 1, true), 3, true);
    assert!(sight::straight_direction(&g, me, off).is_none(), "the test cell must be off the diagonals");
    assert_eq!(
        cast_7(&mut fight, &g, &table, off),
        vec![ServerMessage::Info { code: "1173".into(), params: None }, zero_ap(1)]
    );
    let on = along(&g, me, 1, 2);
    assert!(!cast_7(&mut fight, &g, &table, on).contains(&ServerMessage::ActionRefused));
}

#[test]
fn a_line_spell_cast_on_the_casters_own_cell_is_not_refused() {
    // the game takes a cell as in line with itself: a line spell that reaches the caster's cell (range from 0) casts on it
    let (g, mut fight) = started();
    let table = launch_table((0, 1), 0, "1:0:0:0:0");
    let me = fight.cell_of(1);
    let out = cast_7(&mut fight, &g, &table, me);
    assert!(!out.contains(&ServerMessage::Info { code: "1173".into(), params: None }), "{out:?}");
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300, .. })), "{out:?}");
}

#[test]
fn spell_67_needs_the_sight_from_the_neighbour_cell_and_is_refused_with_1174() {
    let (g, mut fight) = started();
    let mut g = g;
    let me = fight.cell_of(1);
    let target = along(&g, me, 1, 3);
    // the sight from the neighbour (one cell away) to the target passes the cell two away: it blocks
    let blocked = along(&g, me, 1, 2);
    g.cells[blocked as usize].free_sight = false;
    let table_67 = SpellTable::parse("67:1:3:1:3:0:-\n").unwrap();
    let cast_67 = |fight: &mut Fight, g: &Grid| {
        fight.cast(1, g, 67, target, &table_67, &[Starting { spell: 67, level: 1, place: 1 }])
    };
    assert_eq!(cast_67(&mut fight, &g), vec![ServerMessage::Info { code: "1174".into(), params: None }, zero_ap(1)]);
    // the same cast with another spell is not checked for the neighbour: its own sight rule is off
    let plain = launch_table((1, 3), 0, "0:0:0:0:0");
    assert!(!cast_7(&mut fight, &g, &plain, target).contains(&ServerMessage::ActionRefused));
}

#[test]
fn a_spell_that_needs_sight_is_refused_by_a_wall_or_a_fighter_in_between() {
    let (mut g, mut fight) = open_sight();
    let me = fight.cell_of(1);
    let target = along(&g, me, 1, 2);
    let middle = along(&g, me, 1, 1);
    let table = launch_table((1, 3), 1, "0:0:0:0:0");
    assert!(!cast_7(&mut fight, &g, &table, target).contains(&ServerMessage::ActionRefused), "clear sight");
    fight.fighters[0].ap = 6;
    g.cells[middle as usize].free_sight = false;
    assert_eq!(
        cast_7(&mut fight, &g, &table, target),
        vec![ServerMessage::Info { code: "1174".into(), params: None }, zero_ap(1)]
    );
    g.cells[middle as usize].free_sight = true;
    set_cell(&mut fight, MONSTER, middle);
    assert_eq!(
        cast_7(&mut fight, &g, &table, target),
        vec![ServerMessage::Info { code: "1174".into(), params: None }, zero_ap(1)],
        "a fighter in between blocks too"
    );
}

#[test]
fn a_cast_out_of_the_range_is_refused_with_the_range_and_the_distance() {
    let (g, mut fight) = started();
    let me = fight.cell_of(1);
    let near = next_to(&g, me);
    let table = launch_table((2, 3), 0, "0:0:0:0:0");
    assert_eq!(
        cast_7(&mut fight, &g, &table, near),
        vec![ServerMessage::Info { code: "1171".into(), params: Some("2~3~1".into()) }, zero_ap(1)]
    );
}

#[test]
fn the_caster_range_stat_adds_to_the_maximum_only_when_the_level_allows_it() {
    let (g, mut fight) = started();
    let me = fight.cell_of(1);
    fight.add_buff(1, 1, 117, 2, 2, 900);
    let far = along(&g, me, 1, 3);
    let plain = launch_table((1, 1), 0, "0:0:0:0:0");
    assert_eq!(
        cast_7(&mut fight, &g, &plain, far),
        vec![ServerMessage::Info { code: "1171".into(), params: Some("1~1~3".into()) }, zero_ap(1)],
        "without modifiable_range the stat is not read"
    );
    let modifiable = launch_table((1, 1), 0, "0:0:0:0:1");
    assert!(!cast_7(&mut fight, &g, &modifiable, far).contains(&ServerMessage::ActionRefused), "1 + 2 = 3");
}

#[test]
fn a_spell_waits_for_its_cooldown_and_the_count_down_frees_it() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    let table = launch_table((1, 3), 0, "0:0:0:2:0");
    assert!(!cast_7(&mut fight, &g, &table, c1).contains(&ServerMessage::ActionRefused));
    assert_eq!(cast_7(&mut fight, &g, &table, c1), vec![ServerMessage::ActionRefused], "wait of two");
    fight.end_turn_buffs(1);
    assert_eq!(cast_7(&mut fight, &g, &table, c1), vec![ServerMessage::ActionRefused], "still one turn to wait");
    fight.end_turn_buffs(1);
    assert!(!cast_7(&mut fight, &g, &table, c1).contains(&ServerMessage::ActionRefused));
}

#[test]
fn a_spell_stops_at_its_limit_per_turn_and_per_target() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    let far = along(&g, fight.cell_of(1), 3, 1);
    fight.fighters[0].ap = 9;
    let table = launch_table((1, 3), 0, "0:2:0:0:0");
    assert!(!cast_7(&mut fight, &g, &table, c1).contains(&ServerMessage::ActionRefused));
    assert!(!cast_7(&mut fight, &g, &table, far).contains(&ServerMessage::ActionRefused));
    assert_eq!(cast_7(&mut fight, &g, &table, c1), vec![ServerMessage::ActionRefused], "two per turn");
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    let far = along(&g, fight.cell_of(1), 3, 1);
    set_cell(&mut fight, MONSTER, c1);
    fight.fighters[0].ap = 9;
    let table = launch_table((1, 3), 0, "0:0:1:0:0");
    assert!(!cast_7(&mut fight, &g, &table, c1).contains(&ServerMessage::ActionRefused));
    assert_eq!(cast_7(&mut fight, &g, &table, c1), vec![ServerMessage::ActionRefused], "one per target");
    assert!(!cast_7(&mut fight, &g, &table, far).contains(&ServerMessage::ActionRefused), "another target");
}

#[test]
fn a_spell_the_character_does_not_know_or_that_is_out_of_range_or_costs_more_is_refused() {
    let table = SpellTable::parse("7:1:3:1:1:0:100,4,4\n9:1:1:1:1:0:-\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    assert_eq!(fight.cast(1, &g, 9, c1, &table, &known), vec![ServerMessage::ActionRefused], "not known");
    let far = g.neighbor(g.neighbor(200, 3, true), 3, true);
    assert!(g.distance(200, far) > 1, "the cell must be out of range");
    set_cell(&mut fight, MONSTER, far);
    let distance = g.distance(200, far);
    let out_of_range =
        vec![ServerMessage::Info { code: "1171".into(), params: Some(format!("1~1~{distance}")) }, zero_ap(1)];
    assert_eq!(fight.cast(1, &g, 7, far, &table, &known), out_of_range, "out of range");
    set_cell(&mut fight, MONSTER, c1);
    fight.fighters[0].ap = 2;
    let no_ap = vec![ServerMessage::Info { code: "1170".into(), params: Some("2~3".into()) }, zero_ap(1)];
    assert_eq!(fight.cast(1, &g, 7, c1, &table, &known), no_ap, "not enough AP");
    assert_eq!(life_of(&fight, MONSTER), 50);
}

#[test]
fn a_won_fight_gives_one_share_of_the_group_experience_and_kamas_in_range() {
    let reward = |xp, kamas_min, kamas_max| crate::monsters::Reward { xp, kamas_min, kamas_max };
    let (_grid, mut fight) = started();
    fight.foes = vec![(3, reward(200, 50, 70)), (4, reward(300, 10, 10))];
    set_life(&mut fight, FIRST_MONSTER_ID, 0);
    set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
    let gain = fight.gain(1, 1);
    // 1,005 x 1,1 x 500 / 7 (levels 3 and 4 against level 1) = 78,97
    assert!((78..=79).contains(&gain.xp), "{gain:?}");
    assert!((60..=80).contains(&gain.kamas), "{gain:?}");
    assert_eq!(gain, fight.gain(1, 1), "the same fight gives the same kamas");
    let ServerMessage::FightEnded { raw, .. } =
        fight.end_for(1, &[Ending { hero: 1, gain, who: who(), items: Vec::new() }])
    else {
        panic!("no GE")
    };
    let end = retro_protocol::fight::read_fight_end(&raw).expect("the end reads back");
    assert_eq!(end.me, 1);
    let e = &end.entries[0];
    let won = (e.name.as_str(), e.level, e.dead, e.xp_min, e.xp, e.xp_max, e.xp_won, e.kamas_won);
    assert_eq!(won, ("Prova", 4, false, 100, 250, 500, gain.xp as i64, gain.kamas as i64), "{raw}");
}

#[test]
fn direct_damage_is_cut_at_the_life_the_target_had() {
    let table = SpellTable::parse("7:1:2:1:1:0:99,40,40\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 7);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(life_of(&fight, MONSTER), 0, "never below 0");
    assert!(out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -7 })));
}

#[test]
fn a_critical_rate_of_one_is_raised_to_two_on_a_cast() {
    // the game's spell path has no test below 2 before the bonus; the raise to 2 gives half of the casts
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, c1);
    let table =
        SpellTable::parse("7:1:3:1:3:0:100,4,4\n").unwrap().with_criticals("7:1:1:0:0:0:-:-:100,10,10\n").unwrap();
    let mut criticals = 0;
    for _ in 0..200 {
        fight.fighters[0].ap = 6;
        set_life(&mut fight, MONSTER, 50_000);
        let out = cast_7(&mut fight, &g, &table, c1);
        criticals += out.iter().filter(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. })).count();
    }
    assert!((60..=140).contains(&criticals), "{criticals} criticals of 200 casts at rate 1 (raised to 2)");
}

#[test]
fn an_area_effect_hits_every_enemy_of_its_zone() {
    // a hit of 4 on a circle of radius 1 around the cell of the first monster (target 1, enemies only)
    let table = SpellTable::parse("7:1:2:1:2:0:96,4,4\n").unwrap().with_targets("7:1:Cb:1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let second = [1u8, 3, 5, 7]
        .into_iter()
        .map(|d| step(&g, c1, d))
        .find(|&c| c != 200 && c != c1 && g.cell(c).is_some())
        .unwrap();
    set_cell(&mut fight, MONSTER - 1, second);
    fight.cast(1, &g, 7, c1, &table, &known);
    assert!(life_of(&fight, MONSTER) < 50 && life_of(&fight, MONSTER - 1) < 60, "both monsters of the zone are hit");
    assert_eq!(life_of(&fight, 1), 50, "the caster is not an enemy of itself");
}

#[test]
fn target_zero_hits_an_ally_standing_in_the_area() {
    // a hit of 4 on a circle of radius 1 around a cell two steps from the caster, with no target number: the
    // summon of the caster (an ally) and the monster in the zone are both hit
    let table = SpellTable::parse("7:1:2:1:2:0:96,4,4\n").unwrap().with_targets("7:1:Cb:0\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let target = step(&g, next_to(&g, 200), 1);
    let around: Vec<i32> =
        [1u8, 3, 5, 7].into_iter().map(|d| step(&g, target, d)).filter(|&c| c != 200 && g.cell(c).is_some()).collect();
    let (ally_cell, enemy_cell) = (around[0], around[1]);
    set_cell(&mut fight, MONSTER, enemy_cell);
    let sheet = members()[0].2.clone();
    let summon = fight.summon(1, &sheet, ally_cell).unwrap();
    fight.cast(1, &g, 7, target, &table, &known);
    assert!(life_of(&fight, summon) < 50, "the ally in the area is hit");
    assert!(life_of(&fight, MONSTER) < 50, "and so is the enemy");
}

#[test]
fn a_cast_records_its_target_and_its_wait() {
    let (_, mut fight) = started();
    fight.record_launch(1, 7, Some(MONSTER), 2);
    fight.record_launch(1, 7, None, 0);
    assert_eq!(
        fight.launches(1, 7),
        vec![Launch { spell: 7, target: Some(MONSTER), cooldown: 2 }, Launch { spell: 7, target: None, cooldown: 0 },]
    );
    assert!(fight.launches(1, 8).is_empty() && fight.launches(MONSTER, 7).is_empty());
    assert!(fight.on_cooldown(1, 7) && !fight.on_cooldown(1, 8));
}

#[test]
fn a_wait_of_zero_is_forgotten_at_the_end_of_the_casters_turn() {
    let (_, mut fight) = started();
    fight.record_launch(1, 7, None, 0);
    assert!(!fight.on_cooldown(1, 7), "no wait, so it can be cast again in the same turn");
    assert_eq!(fight.launches(1, 7).len(), 1, "the per-turn count still sees it this turn");
    fight.end_turn_buffs(1);
    assert!(fight.launches(1, 7).is_empty());
}

#[test]
fn a_vitality_spell_on_oneself_raises_the_life_and_the_maximum_by_its_value() {
    let table = SpellTable::parse("8:1:2:0:0:0:125,20,20,3,0,0d0+20\n").unwrap();
    let known = [Starting { spell: 8, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let (life, max) = (life_of(&fight, 1), fight.fighters[0].max_life);
    fight.cast(1, &g, 8, 200, &table, &known);
    assert_eq!((life_of(&fight, 1), fight.fighters[0].max_life), (life + 20, max + 20));
}

#[test]
fn a_chatiment_put_on_a_fighter_adds_its_characteristic_when_the_fighter_takes_damage() {
    // the effect 606 (characteristic 118, dice 1d1+5) then a damage of 10 in one cast: the target takes the 10 and
    // gets 118 at 6 for the rest of the fight, announced before its life is taken (the game's order)
    let table = SpellTable::parse("7:1:2:1:1:0:606,118,0,3,0,1d1+5|96,10,10\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(life_of(&fight, MONSTER), 40);
    let added = fight
        .fighters
        .iter()
        .find(|f| f.id == MONSTER)
        .unwrap()
        .buffs
        .iter()
        .any(|b| b.effect == 118 && b.value == 6 && b.turns == -1 && b.caster == 1);
    assert!(added, "the characteristic is added with the roll and no turn count");
    let buff = game(Some(1), FightAction::Buff { effect: 118, caster: 1, target: MONSTER, value: 6, turns: -1 });
    let hit = game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 });
    let at = out.iter().position(|m| *m == buff).expect("the GA 7 is sent");
    assert!(out.iter().position(|m| *m == hit).unwrap() > at, "the buff is announced before the damage");
}

#[test]
fn the_79_with_chance_0_multiplies_the_damage_and_the_life_takes_it() {
    let (_g, mut fight) = started();
    monster_with_life(&mut fight, 50);
    fight.put_reacting(1, MONSTER, &line_79(3, 2, 0), 900);
    let (raw, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
    assert_eq!(raw, 30, "the damage times the damage factor");
    assert!(out.is_empty(), "the 79 sends nothing of its own at the hit");
    let v = fight.take_life(MONSTER, raw);
    assert_eq!(v, 30);
    assert_eq!(life_of(&fight, MONSTER), 20);
}

#[test]
fn the_788_does_not_trigger_for_the_spells_of_its_list() {
    for spell in [66, 71, 196, 213, 181, 200] {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 50);
        fight.put_reacting(1, MONSTER, &line_788(118, 8), 900);
        let (_, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, spell, 10);
        assert!(out.is_empty(), "spell {spell} gives no gain");
        assert_eq!(fight.punishment_of(MONSTER, 118), 0);
    }
}

#[test]
fn the_788_gain_is_taken_from_the_damage_after_the_79_multiplies_it() {
    let (_g, mut fight) = started();
    monster_with_life(&mut fight, 50);
    fight.put_reacting(1, MONSTER, &line_79(2, 1, 0), 900);
    fight.put_reacting(1, MONSTER, &line_788(118, 100), 900);
    let (raw, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
    assert_eq!(raw, 20);
    let gain = game(Some(1), FightAction::Buff { effect: 118, caster: 1, target: MONSTER, value: 10, turns: 5 });
    assert!(out.contains(&gain), "the character's half of the 20 that the 79 made");
}

#[test]
fn the_roll_of_a_chatiment_is_the_maximum_with_782_on_the_target_and_the_minimum_with_781_on_the_caster() {
    let line = Effect { dice: spells::Dice::parse("2d6+3"), ..Effect::new(606, 118, 0) };
    let (_, mut fight) = started();
    let roll = fight.on_hit_jet(1, MONSTER, &line, 7);
    assert!((5..=15).contains(&roll), "a draw of 2d6+3 is from 5 to 15");
    fight.add_buff(MONSTER, 1, 782, 0, 1, 900);
    assert_eq!(fight.on_hit_jet(1, MONSTER, &line, 7), 15, "782 on the target: the maximum");
    let (_, mut fight) = started();
    fight.add_buff(1, 1, 781, 0, 1, 900);
    assert_eq!(fight.on_hit_jet(1, MONSTER, &line, 7), 5, "781 on the caster: the minimum");
}

#[test]
fn a_gie_duration_keeps_the_local_change_and_a_damage_with_turns_announces_its_packet() {
    let b = Buff {
        effect: 79,
        value: -1,
        turns: 3,
        caster: 1,
        spell: 900,
        spell_level: 0,
        debuffable: true,
        over_time: None,
        on_hit: None,
        state: None,
    };
    let line = Effect { third: 30, ..Effect::new(79, 10, 20) };
    assert_eq!(gie_packet(&b, 1, 1, 900, Some(&line)).duration, 2, "on oneself: one turn less");
    assert_eq!(gie_packet(&b, 5, 1, 900, Some(&line)).duration, 3, "on another fighter: the stored turns");
    let (_g, mut fight) = started();
    let e = Effect { turns: 2, ..Effect::new(96, 3, 9) };
    let out = fight.put_over_time(1, MONSTER, &e, 40, 900);
    let gie = BuffPacket {
        effect: 96,
        target: MONSTER,
        fields: vec!["3".into(), "9".into(), "".into(), "".into()],
        duration: 2,
        spell: 900,
    };
    assert_eq!(out, vec![ServerMessage::FightBuff(gie)], "the packet only, with the line's raw values");
    let held = &fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs[0];
    assert!(held.over_time.is_some(), "the buff still acts at the start of the holder's turn");
}

#[test]
fn a_range_zero_attack_is_never_launched_at_a_foe_two_cells_away() {
    let (g, mut fight, table) = range_zero_fight();
    let far = free_cell_at(&g, &fight, 200, 2);
    set_cell(&mut fight, MONSTER, far);
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    let level = table.level(7, 1).unwrap();
    assert_eq!(fight.attack_cell(&g, MONSTER, 1, 7, level), None);
    assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 7, level: 1 }));
}

#[test]
fn a_line_spell_off_the_diagonals_is_not_listed() {
    let (g, mut fight, table) = spell_fight(8, "8:1:3:1:3:0:6,1,1\n", None);
    let off = g.neighbor(along(&g, 200, 1, 2), 3, true);
    assert!(sight::straight_direction(&g, off, 200).is_none(), "the test cell is off the diagonals");
    set_cell(&mut fight, MONSTER, off);
    set_mp_ap(&mut fight, MONSTER, 0, 6);
    assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
}

#[test]
fn best_spell_for_target_keeps_the_outer_spell_of_a_pair_as_the_game_does() {
    let (g, mut fight) = started();
    // 91 gives 500 times the middle: "1d4+0" has a middle of 2 (1000, spell 8), "2d5+1" a middle of 7 (3500, spell 7)
    let table = SpellTable::parse(
        "7:1:3:0:1:0:91,4,4,0,100,2d5+1\n8:1:3:0:1:0:91,4,4,0,100,1d4+0\n9:1:3:0:1:0:91,4,4,0,100,0d0+0\n",
    )
    .unwrap()
    .with_types("7:0\n8:0\n9:0\n")
    .unwrap();
    let near = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, near);
    let hero_cell = fight.cell_of(1);
    let best = |list: &[(u32, u8)]| fight.best_spell_for_target(&g, &table, MONSTER, hero_cell, list);
    assert_eq!(best(&[(7, 1)]), Some((7, 1)), "one spell: that spell");
    assert_eq!(best(&[(9, 1)]), None, "no influence: no spell");
    // 8 then 7 is the best pair (1000 + 3500 in 6 AP), but the outer spell of the first pair that sets the maximum is 8
    assert_eq!(best(&[(8, 1), (7, 1)]), Some((8, 1)), "the game returns the outer spell of the pair");
}

#[test]
fn spell_67_checks_only_the_neighbour_sight_even_when_its_table_asks_for_sight() {
    // the monster three cells away; the cell two away (its neighbour towards the hero) blocks the common sight of
    // the spell 8, but not the neighbour sight of the spell 67 (which only looks at the cell next to the hero)
    for (spell, listed) in [(67u32, true), (8u32, false)] {
        let (mut g, mut fight, table) = spell_fight(spell, &format!("{spell}:1:3:1:3:1:-\n"), None);
        for c in &mut g.cells {
            c.free_sight = true;
        }
        let blocked = along(&g, 200, 3, 2);
        g.cells[blocked as usize].free_sight = false;
        set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        let item = Ia1Item::Cast { goal: 1, spell, level: 1 };
        assert_eq!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&item), listed, "spell {spell}");
    }
}

#[test]
fn move_autour_falls_back_to_a_foe_when_no_free_cell_is_round_the_target() {
    // the hero has its four diagonals taken by allies of the monster: the monster walks to the other foe instead
    let (g, mut fight) = started();
    let hero_cell = fight.cell_of(1);
    let team = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().team;
    for (k, d) in [1u8, 3, 5, 7].into_iter().enumerate() {
        add_clone(&mut fight, MONSTER, 200 + k as i64, g.neighbor(hero_cell, d, false));
    }
    let other = g.neighbor(g.neighbor(hero_cell, 1, false), 1, false);
    let other = g.neighbor(other, 3, false);
    add_clone(&mut fight, 1, 300, other);
    fight.fighters.last_mut().unwrap().team = if team == 0 { 1 } else { 0 };
    let start = along(&g, hero_cell, 5, 3);
    set_cell(&mut fight, MONSTER, start);
    set_mp_ap(&mut fight, MONSTER, 10, 6);
    let mut out = Vec::new();
    assert!(fight.move_autour(&g, MONSTER, 1, 5, &mut out), "it walks to a cell round the other foe");
    assert_ne!(fight.cell_of(MONSTER), start);
    assert!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().mp < 10);
}

fn known7() -> [Starting; 1] {
    [Starting { spell: 7, level: 1, place: 1 }]
}

fn cast_line(line: &str, on_self: bool) -> (Fight, Vec<ServerMessage>, i32) {
    let (g, mut fight) = started();
    let cell = if on_self { fight.cell_of(1) } else { next_to(&g, fight.cell_of(1)) };
    if !on_self {
        set_cell(&mut fight, MONSTER, cell);
    }
    let table = SpellTable::parse(&format!("7:1:3:0:1:0:{line}\n")).unwrap();
    // a cast on the caster's own cell uses range 0; the line above allows 0 to 1
    let cell = if on_self { fight.cell_of(1) } else { cell };
    let out = fight.cast(1, &g, 7, cell, &table, &known7());
    (fight, out, cell)
}

#[test]
fn effect_9_steps_back_and_cancels_the_hit() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    let table = SpellTable::parse("7:1:3:1:1:0:9,101,1,3,0,0d0+0|100,20,20\n").unwrap();
    let out = fight.cast(1, &g, 7, cell, &table, &known7());
    assert_ne!(fight.cell_of(MONSTER), cell, "the holder is pushed off the cell");
    assert_eq!(life_of(&fight, MONSTER), 50, "the hit that pushed does no damage");
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 5, .. })));
}

#[test]
fn effect_9_blocked_at_the_first_cell_is_a_collision_of_28_to_33_with_the_move_sent_to_cell_0() {
    let (g, mut fight) = started_two();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    set_cell(&mut fight, 2, next_to(&g, cell));
    let table = SpellTable::parse("7:1:3:1:1:0:9,101,1,3,0,0d0+0|100,20,20\n").unwrap();
    let out = fight.cast(1, &g, 7, cell, &table, &known7());
    assert_eq!(fight.cell_of(MONSTER), cell, "nothing moves");
    let lost = 50 - life_of(&fight, MONSTER);
    assert!((28..=33).contains(&lost), "the collision takes {lost}");
    assert!(out.iter().any(|m| matches!(
        m,
        ServerMessage::GameAction { kind: 5, fields, .. } if fields.get(1).is_some_and(|f| f == &format!("{MONSTER},0"))
    )));
}

#[test]
fn effect_9_blocked_after_a_cell_pushes_the_cells_it_can_and_takes_no_damage() {
    let (g, mut fight) = started_two();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    set_cell(&mut fight, 2, along(&g, cell, 1, 2));
    let table = SpellTable::parse("7:1:3:1:1:0:9,101,1,3,0,0d0+0|100,20,20\n").unwrap();
    fight.cast(1, &g, 7, cell, &table, &known7());
    assert_eq!(fight.cell_of(MONSTER), next_to(&g, cell), "one cell of the three");
    assert_eq!(life_of(&fight, MONSTER), 50);
}

#[test]
fn effect_81_heals_up_to_the_missing_life() {
    let (g, mut fight) = started();
    set_life(&mut fight, 1, 30);
    let table = SpellTable::parse("7:1:3:0:0:0:81,10,10\n").unwrap();
    let out = fight.cast(1, &g, 7, fight.cell_of(1), &table, &known7());
    assert_eq!(life_of(&fight, 1), 40);
    assert!(
        out.iter().any(|m| matches!(
            m,
            ServerMessage::GameAction { kind: 108, fields, .. } if fields.get(1).is_some_and(|f| f == "1,10,2")
        )),
        "the 81 heal carries the colour 2"
    );
}

#[test]
fn effect_107_sends_damage_back_to_the_attacker() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    let table = SpellTable::parse("7:1:3:1:1:0:107,5,-1,3,0,0d0+0|100,20,20\n").unwrap();
    let out = fight.cast(1, &g, 7, cell, &table, &known7());
    assert_eq!(life_of(&fight, MONSTER), 35, "the hit keeps what was not sent back");
    assert_eq!(life_of(&fight, 1), 45, "the attacker takes the part sent back");
    assert!(out.iter().any(|m| matches!(
        m,
        ServerMessage::GameAction { kind: 107, fields, .. }
            if fields.len() == 2 && fields[0] == "-1" && fields[1] == format!("{MONSTER},5")
    )));
}

#[test]
fn effect_107_on_a_percent_life_hit_is_resisted_by_the_element_of_that_hit() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    monster_with_life(&mut fight, 50);
    fight.fighters[0].life = 100;
    fight.fighters[0].max_life = 100;
    fight.add_buff(1, 1, 211, 50, -1, 900);
    let table = SpellTable::parse("7:1:3:1:1:0:107,20,-1,3,0,0d0+0|85,0,0,0,0,1d1+49\n").unwrap();
    fight.cast(1, &g, 7, cell, &table, &known7());
    assert_eq!(life_of(&fight, 1), 90, "20 sent back, halved by the water resistance of the attacker");
    assert!(life_of(&fight, MONSTER) < 50, "the monster still takes the rest of the hit");
}

#[test]
fn effect_115_is_a_critical_bonus() {
    let (fight, _, _) = cast_line("115,6,6", true);
    let bonus = fight.total_stats(1).effect(crate::items::effect::CRITICAL);
    assert_eq!(bonus, 6);
    assert!(crate::formulas::critical_rate(10 - bonus, 0) < crate::formulas::critical_rate(10, 0));
}

#[test]
fn effect_116_lowers_the_spell_range() {
    let (fight, _, _) = cast_line("116,2,2", true);
    let ranged = SpellTable::parse("8:1:3:1:5:0:100,1,1\n").unwrap().with_targets("8:1:-:-:0:0:0:0:0:1\n").unwrap();
    let level = ranged.level(8, 1).unwrap();
    assert_eq!(fight.spell_range(1, level), (1, 3));
}

#[test]
fn effect_117_raises_the_spell_range() {
    let (fight, _, _) = cast_line("117,2,2", true);
    let ranged = SpellTable::parse("8:1:3:1:5:0:100,1,1\n").unwrap().with_targets("8:1:-:-:0:0:0:0:0:1\n").unwrap();
    let level = ranged.level(8, 1).unwrap();
    assert_eq!(fight.spell_range(1, level), (1, 7));
}

#[test]
fn effect_122_is_kept_as_a_stat() {
    let (fight, _, _) = cast_line("122,3,3", true);
    assert_eq!(fight.total_stats(1).effect(122), 3);
}

#[test]
fn effect_130_moves_kamas_to_the_caster() {
    let g = grid();
    let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
    fight.join_hero(2, hero()).unwrap();
    fight.set_ready(1, true);
    fight.set_ready(2, true);
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, 2, cell);
    fight.fighters.iter_mut().find(|f| f.id == 2).unwrap().kamas = 3;
    let table = SpellTable::parse("7:1:3:1:1:0:130,10,10\n").unwrap();
    let out = fight.cast(1, &g, 7, cell, &table, &known7());
    let kamas = |id: i64| fight.fighters.iter().find(|f| f.id == id).unwrap().kamas;
    assert_eq!(kamas(2), 0, "the target cannot go below 0");
    assert_eq!(kamas(1), 10, "the caster gains the whole roll");
    assert!(out.iter().any(|m| matches!(
        m,
        ServerMessage::GameAction { kind: 130, fields, .. } if fields.as_slice() == ["1", "10"]
    )));
}

#[test]
fn effect_131_damages_for_the_ap_spent() {
    let (g, mut fight) = started();
    let table = SpellTable::parse("7:1:3:0:0:0:131,3,5,2,0,0d0+0\n").unwrap();
    fight.cast(1, &g, 7, fight.cell_of(1), &table, &known7());
    assert_eq!(life_of(&fight, 1), 50, "nothing at the cast");
    let out = fight.pass(1, &g, &table);
    assert_eq!(life_of(&fight, 1), 45);
    assert!(out.iter().any(|m| matches!(
        m,
        ServerMessage::GameAction { kind: 100, fields, .. } if fields.get(1).is_some_and(|f| f == "1,-5")
    )));
}

#[test]
fn effect_131_counts_the_ap_spent_even_when_ap_come_back_in_the_turn() {
    let (g, mut fight) = started();
    let table = SpellTable::parse("7:1:3:0:0:0:131,3,5,2,0,0d0+0\n").unwrap();
    fight.cast(1, &g, 7, fight.cell_of(1), &table, &known7());
    fight.fighters[0].ap += 3;
    fight.pass(1, &g, &table);
    assert_eq!(life_of(&fight, 1), 45, "the 3 AP the cast spent still count after a gain of 3");
}

#[test]
fn effect_140_skips_the_turn_before_it_starts() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    let table = SpellTable::parse("7:1:3:1:1:0:140,0,0,2,0,0d0+0\n").unwrap();
    fight.cast(1, &g, 7, cell, &table, &known7());
    let out = fight.pass(1, &g, &table);
    assert!(out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(id) if *id == MONSTER)));
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == MONSTER)));
}

#[test]
fn effect_141_kills_and_spares_monster_1088() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    let table = SpellTable::parse("7:1:3:1:1:0:141,0,0\n").unwrap();
    fight.cast(1, &g, 7, cell, &table, &known7());
    assert!(life_of(&fight, MONSTER) <= 0);

    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().template = Some(1088);
    let table = SpellTable::parse("7:1:3:1:1:0:141,0,0\n").unwrap();
    fight.cast(1, &g, 7, cell, &table, &known7());
    assert_eq!(life_of(&fight, MONSTER), 50);
}

#[test]
fn effect_143_heals_like_a_spell_heal() {
    let (g, mut fight) = started();
    set_life(&mut fight, 1, 30);
    let table = SpellTable::parse("7:1:3:0:0:0:143,10,10\n").unwrap();
    let out = fight.cast(1, &g, 7, fight.cell_of(1), &table, &known7());
    assert_eq!(life_of(&fight, 1), 40);
    assert!(out.iter().any(|m| matches!(
        m,
        ServerMessage::GameAction { kind: 108, fields, .. } if fields.get(1).is_some_and(|f| f == "1,10")
    )));
}

#[test]
fn effect_144_puts_two_damage_malus_buffs() {
    let (fight, _, _) = cast_line("144,4,4,2,0,0d0+0", false);
    let values: Vec<i64> = fight
        .fighters
        .iter()
        .find(|f| f.id == MONSTER)
        .unwrap()
        .buffs
        .iter()
        .filter(|b| b.effect == 145)
        .map(|b| b.value)
        .collect();
    assert_eq!(values, vec![4, 4]);
}

#[test]
fn effect_144_draws_once_for_the_whole_zone_and_every_target_gets_the_same_values() {
    let table = SpellTable::parse("7:1:2:1:2:0:144,0,0,2,0,1d30+0\n").unwrap().with_targets("7:1:Cb:0\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let target = step(&g, next_to(&g, 200), 1);
    let around: Vec<i32> =
        [1u8, 3, 5, 7].into_iter().map(|d| step(&g, target, d)).filter(|&c| c != 200 && g.cell(c).is_some()).collect();
    let sheet = members()[0].2.clone();
    let summon = fight.summon(1, &sheet, around[0]).unwrap();
    set_cell(&mut fight, MONSTER, around[1]);
    fight.cast(1, &g, 7, target, &table, &known);
    let values = |id: i64| -> Vec<i64> {
        fight
            .fighters
            .iter()
            .find(|f| f.id == id)
            .unwrap()
            .buffs
            .iter()
            .filter(|b| b.effect == 145)
            .map(|b| b.value)
            .collect()
    };
    assert_eq!(values(MONSTER).len(), 2);
    assert_eq!(values(MONSTER), values(summon), "one draw per effect, not one per target");
}

#[test]
fn effect_145_lowers_the_casters_damage() {
    let (mut fight, _, _) = cast_line("145,5,5", true);
    assert_eq!(fight.total_stats(1).effect(crate::formulas::id::DAMAGE), -5);
    hit_of(&mut fight, 1, MONSTER, 100, 4);
    assert_eq!(life_of(&fight, MONSTER), 50, "a roll of 4 is cancelled by 5 of malus");
}

#[test]
fn effect_164_takes_a_percent_off_the_hit() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    let table = SpellTable::parse("21:1:3:1:1:0:164,50,50|100,20,20\n").unwrap();
    let known = [Starting { spell: 21, level: 1, place: 1 }];
    fight.cast(1, &g, 21, cell, &table, &known);
    let turns = fight
        .fighters
        .iter()
        .find(|f| f.id == MONSTER)
        .unwrap()
        .buffs
        .iter()
        .find(|b| b.effect == 164)
        .map(|b| b.turns);
    assert_eq!(turns, Some(-1), "a monster keeps the percent for the fight");
    assert_eq!(life_of(&fight, MONSTER), 40, "20 loses half");
}

#[test]
fn effect_165_stores_the_second_value_on_the_caster() {
    let (g, mut fight) = started();
    fight.hero_lines.get_mut(&1).unwrap().class = 1;
    fight.weapons.insert(
        1,
        Weapon {
            kind: 4,
            ap: 4,
            min_range: 1,
            max_range: 1,
            critical_rate: 0,
            failure_rate: 0,
            critical_bonus: 0,
            effects: vec![Effect::new(100, 10, 10)],
            heal: None,
        },
    );
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    let table = SpellTable::parse("390:1:0:1:1:0:165,4,10\n").unwrap();
    let known = [Starting { spell: 390, level: 1, place: 1 }];
    fight.cast(1, &g, 390, cell, &table, &known);
    fight.strike(1, &g, cell, &SpellTable::default());
    let buff = fight.fighters.iter().find(|f| f.id == 1).unwrap().buffs.iter().find(|b| b.effect == 165).unwrap();
    assert_eq!((buff.value, buff.spell), (10, 390));
    assert!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs.iter().all(|b| b.effect != 165));
    assert_eq!(life_of(&fight, MONSTER), 39, "10 raised by 10 percent of mastery");
}

#[test]
fn effect_171_is_a_critical_malus() {
    let (fight, _, _) = cast_line("171,4,4", true);
    assert_eq!(fight.total_stats(1).effect(crate::items::effect::CRITICAL), -4);
    assert!(crate::formulas::critical_rate(14, 0) > crate::formulas::critical_rate(10, 0));
}

#[test]
fn effect_179_lowers_the_heal() {
    let (g, mut fight) = started();
    set_life(&mut fight, 1, 20);
    let table = SpellTable::parse("7:1:3:0:0:0:179,10,10|81,20,20\n").unwrap();
    fight.cast(1, &g, 7, fight.cell_of(1), &table, &known7());
    assert_eq!(life_of(&fight, 1), 30, "a heal roll of 20 loses 10");
}

#[test]
fn effect_183_lowers_magical_damage() {
    let (mut fight, _, _) = cast_line("183,10,10", false);
    assert_eq!(fight.total_stats(MONSTER).effect(crate::formulas::id::MAGICAL_REDUCTION), 10);
    hit_of(&mut fight, 1, MONSTER, 99, 30);
    assert_eq!(life_of(&fight, MONSTER), 30);
}

#[test]
fn effect_184_lowers_physical_damage() {
    let (mut fight, _, _) = cast_line("184,10,10", false);
    assert_eq!(fight.total_stats(MONSTER).effect(crate::formulas::id::PHYSICAL_REDUCTION), 10);
    hit_of(&mut fight, 1, MONSTER, 100, 30);
    assert_eq!(life_of(&fight, MONSTER), 30);
}

#[test]
fn effect_185_puts_a_rooted_copy_on_the_cast_cell() {
    let (g, fight) = started();
    let mut sheets = std::collections::BTreeMap::new();
    sheets.insert((282u32, 1u8), members()[0].2.clone());
    let mut fight = fight.with_summon_sheets(sheets);
    let order = fight.order.clone();
    let free = cells()
        .into_iter()
        .find(|&c| fight.fighters.iter().all(|f| f.cell != c) && (1..=8).contains(&g.distance(fight.cell_of(1), c)));
    let free = free.expect("a free cell in range");
    let table = SpellTable::parse("7:1:3:0:8:0:185,282,1\n").unwrap();
    let out = fight.cast(1, &g, 7, free, &table, &known7());
    let (cell, state, summoner, is_clone, id) = {
        let copy = fight.fighters.iter().find(|f| f.template == Some(282)).expect("the copy");
        (copy.cell, copy.states.get(&6).copied(), copy.summoner, copy.clone, copy.id)
    };
    assert_eq!(cell, free);
    assert_eq!(state, Some(9999));
    assert_eq!(summoner, Some(1));
    assert!(!is_clone);
    assert!(!fight.order.contains(&id));
    assert_eq!(fight.order, order);
    assert!(out.iter().any(|m| m.write().starts_with("GA;185;1;+")), "{out:?}");
    assert!(!out.iter().any(|m| m.write().starts_with("GA;999")));
    let other = cells().into_iter().find(|&c| {
        c != free && fight.fighters.iter().all(|f| f.cell != c) && (0..=8).contains(&g.distance(fight.cell_of(1), c))
    });
    let other = other.expect("another free cell in range");
    let summon = SpellTable::parse("8:1:3:0:8:0:181,282,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }, Starting { spell: 8, level: 1, place: 2 }];
    fight.cast(1, &g, 8, other, &summon, &known);
    assert!(
        fight.fighters.iter().any(|f| f.template == Some(282) && f.id != id && fight.order.contains(&f.id)),
        "the rooted copy does not use the summon limit"
    );
    assert!(!fight.order.contains(&id));
}

#[test]
fn effect_186_lowers_the_damage_factor() {
    let (mut fight, _, _) = cast_line("186,50,50", false);
    hit_of(&mut fight, 1, MONSTER, 100, 40);
    assert_eq!(life_of(&fight, MONSTER), 30, "a factor of 50 leaves half of 40");
}

#[test]
fn effect_220_returns_damage_to_the_caster() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    let table = SpellTable::parse("7:1:3:1:1:0:220,8,8,1,0,0d0+0|100,20,20\n").unwrap();
    let out = fight.cast(1, &g, 7, cell, &table, &known7());
    assert_eq!(life_of(&fight, MONSTER), 38, "20 loses the stored 8");
    assert_eq!(life_of(&fight, 1), 42);
    assert!(out.iter().any(|m| matches!(
        m,
        ServerMessage::GameAction { kind: 107, fields, .. }
            if fields.len() == 2 && fields[0] == "-1" && fields[1] == format!("{MONSTER},8")
    )));
}

#[test]
fn effect_232_adds_a_damage_buff_when_one_is_already_active() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().template = Some(232);
    fight.add_buff(MONSTER, 1, 112, 1, -1, 9);
    let table = SpellTable::parse("7:1:3:1:1:0:100,5,5\n").unwrap();
    let out = fight.cast(1, &g, 7, cell, &table, &known7());
    let extra: Vec<i32> = fight
        .fighters
        .iter()
        .find(|f| f.id == MONSTER)
        .unwrap()
        .buffs
        .iter()
        .filter(|b| b.effect == 112 && b.value == 5)
        .map(|b| b.turns)
        .collect();
    assert_eq!(extra, vec![-1]);
    assert!(out.iter().any(|m| matches!(
        m,
        ServerMessage::GameAction { kind: 112, fields, .. }
            if fields.len() == 2 && fields[0] == "1" && fields[1] == format!("{MONSTER},5,-1")
    )));
}

#[test]
fn effect_233_takes_life_from_the_caster_on_a_neutral_hit() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().template = Some(233);
    let known = [Starting { spell: 21, level: 1, place: 1 }];
    let loss = SpellTable::parse("21:1:3:1:1:0:168,0,0\n").unwrap();
    fight.cast(1, &g, 21, cell, &loss, &known);
    let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    let points = monster.buffs.iter().find(|b| b.effect == 128).map(|b| (b.value, b.turns, b.caster));
    assert_eq!(points, Some((1, 2, 1)));
    assert_eq!(monster.mp, 4, "the point is given now");
    set_life(&mut fight, 1, 30);
    let table = SpellTable::parse("21:1:3:1:1:0:100,5,5\n").unwrap();
    let out = fight.cast(1, &g, 21, cell, &table, &known);
    assert_eq!(life_of(&fight, 1), 10, "20 missing life comes off the caster");
    assert!(out.iter().any(|m| matches!(
        m,
        ServerMessage::GameAction { kind: 108, fields, .. }
            if fields.len() == 2 && fields[0] == "1" && fields[1] == format!("{MONSTER},20")
    )));
}

#[test]
fn effect_320_trades_range_once_for_the_zone() {
    let (fight, _, _) = cast_line("320,1,-1,1,0,0d0+1", false);
    let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert_eq!(monster.buffs.iter().find(|b| b.effect == 116).map(|b| b.value), Some(1));
    assert_eq!(fight.total_stats(1).effect(117), 1);
    let ranged = SpellTable::parse("8:1:3:1:5:0:100,1,1\n").unwrap().with_targets("8:1:-:-:0:0:0:0:0:1\n").unwrap();
    let level = ranged.level(8, 1).unwrap();
    assert_eq!(fight.spell_range(1, level), (1, 6));
    assert_eq!(fight.spell_range(MONSTER, level), (1, 4));
}

#[test]
fn effect_423_sets_one_element_state_and_clears_the_others() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    {
        let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        monster.template = Some(423);
        monster.states.insert(38, 1);
        monster.states.insert(36, 1);
        monster.states.insert(35, 1);
    }
    let table = SpellTable::parse("7:1:3:1:1:0:99,5,5\n").unwrap();
    let out = fight.cast(1, &g, 7, cell, &table, &known7());
    let states = &fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().states;
    assert_eq!(states.get(&37), Some(&1));
    assert!(states.get(&38).is_none() && states.get(&36).is_none() && states.get(&35).is_none());
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 950, .. })));
}

#[test]
fn template_1045_turns_state_30_on_and_29_off_by_the_line_and_the_reverse() {
    for (line, on, off) in [("99,5,5", 30, 29), ("96,5,5", 29, 30)] {
        let (g, mut fight) = started();
        let cell = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, cell);
        {
            let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
            monster.template = Some(1045);
            monster.states.insert(off, 1);
        }
        let table = SpellTable::parse(&format!("7:1:3:1:1:0:{line}\n")).unwrap();
        let out = fight.cast(1, &g, 7, cell, &table, &known7());
        let states = &fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().states;
        assert_eq!(states.get(&on), Some(&1));
        assert!(!states.contains_key(&off));
        let packets = out.iter().filter(|m| matches!(m, ServerMessage::GameAction { kind: 950, .. })).count();
        assert_eq!(packets, 2, "one packet for the state on and one for the state off");
    }
}

#[test]
fn a_team_one_character_is_not_treated_as_a_monster() {
    let g = grid();
    let mut fight =
        Fight::between_players(crate::pvp::PvpKind::Challenge, &g, (1, 200, hero()), (2, 202, hero()), &cells(), None)
            .unwrap();
    let stored = fight.add_buff(2, 1, 118, 5, 0, 9);
    assert_eq!(stored.turns, 0, "a character on team 1 keeps a buff of 0 turns");
    assert!(fight.is_character_side(2));
    fight.fighters.iter_mut().find(|f| f.id == 2).unwrap().stats.add(214, 80);
    let (damage, _) = fight.damage_before_hit(1, 2, 100, 100);
    assert_eq!(damage, 50, "a character's percent resistance stops at 50");
    let before = fight.fighters.iter().find(|f| f.id == 2).unwrap().max_life;
    fight.take_life(2, 10);
    let after = fight.fighters.iter().find(|f| f.id == 2).unwrap().max_life;
    assert_eq!(after, before - 1);
    let (_, mut monsters) = started();
    let stored = monsters.add_buff(MONSTER, 1, 122, 5, 0, 9);
    assert_eq!(stored.turns, -1, "a monster on team 1 keeps a buff of 0 turns for the fight");
}

#[test]
fn effect_666_changes_nothing() {
    let (fight, _, _) = cast_line("666,-1,-1", false);
    assert_eq!(life_of(&fight, MONSTER), 50);
    assert!(fight.fighters.iter().all(|f| f.buffs.iter().all(|b| b.effect != 666)));
}

#[test]
fn effect_776_stores_one_roll_for_the_target() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    let table = SpellTable::parse("421:1:3:1:1:0:776,10,-1,5,0,0d0+10\n").unwrap();
    let known = [Starting { spell: 421, level: 1, place: 1 }];
    fight.cast(1, &g, 421, cell, &table, &known);
    let buff = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs.iter().find(|b| b.effect == 776);
    assert_eq!(buff.map(|b| (b.value, b.turns)), Some((10, 5)));
}

#[test]
fn effect_780_revives_the_last_ally_on_the_cast_cell() {
    let (g, mut fight) = started();
    let cast_on = along(&g, 200, 1, 2);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
    set_cell(&mut fight, MONSTER - 1, along(&g, 200, 7, 3));
    add_clone(&mut fight, MONSTER, -3000, along(&g, 200, 5, 4));
    fight.fighters.iter_mut().find(|f| f.id == -3000).unwrap().team = 0;
    fight.take_life(-3000, 10_000);
    assert!(fight.dead.contains(&-3000), "a life loss records the corpse");
    let table = SpellTable::parse("7:1:3:1:5:0:780,90,-1,0,0,0d0+90\n").unwrap();
    let out = fight.cast(1, &g, 7, cast_on, &table, &known7());
    let revived = fight.fighters.iter().find(|f| f.id == -3000).unwrap();
    assert_eq!((revived.life, revived.max_life, revived.cell, revived.summoner), (45, 50, cast_on, Some(1)));
    let at = fight.order.iter().position(|&id| id == 1).unwrap();
    assert_eq!(fight.order[at + 1], -3000);
    assert_eq!(fight.current, at);
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 780, .. })));
}

#[test]
fn effect_783_pushes_the_neighbour_onto_the_cast_cell() {
    let (g, mut fight) = started();
    let step = along(&g, 200, 1, 1);
    let cell = along(&g, 200, 1, 2);
    set_cell(&mut fight, MONSTER, step);
    set_cell(&mut fight, MONSTER - 1, along(&g, 200, 3, 4));
    let table = SpellTable::parse("7:1:3:1:2:0:783,-1,-1\n").unwrap();
    let out = fight.cast(1, &g, 7, cell, &table, &known7());
    assert_eq!(fight.cell_of(MONSTER), cell);
    assert!(out.iter().any(|m| matches!(
        m,
        ServerMessage::GameAction { kind: 5, fields, .. } if fields.first().is_some_and(|s| s == "1")
    )));
}

#[test]
fn effect_784_sends_a_fighter_back_to_the_start_cell() {
    let (g, mut fight) = started();
    let home = fight.cell_of(MONSTER);
    let away = along(&g, 200, 3, 3);
    let away = if away == home { along(&g, 200, 5, 4) } else { away };
    set_cell(&mut fight, MONSTER, away);
    let table = SpellTable::parse("7:1:3:0:0:0:784,-1,-1\n").unwrap();
    fight.cast(1, &g, 7, fight.cell_of(1), &table, &known7());
    assert_eq!(fight.cell_of(MONSTER), home);
}

#[test]
fn effect_786_heals_the_attacker_before_the_damage_packet() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    set_life(&mut fight, 1, 30);
    let table = SpellTable::parse("1687:1:3:1:1:0:786,-1,-1|100,10,10\n").unwrap();
    let known = [Starting { spell: 1687, level: 1, place: 1 }];
    let out = fight.cast(1, &g, 1687, cell, &table, &known);
    assert_eq!((life_of(&fight, 1), life_of(&fight, MONSTER)), (40, 40));
    let heal = out.iter().position(|m| {
        matches!(m, ServerMessage::GameAction { kind: 100, fields, .. }
            if fields.first().is_some_and(|s| s == &MONSTER.to_string())
                && fields.get(1).is_some_and(|s| s == "1,+10"))
    });
    let hit = out.iter().position(|m| {
        matches!(m, ServerMessage::GameAction { kind: 100, fields, .. }
            if fields.first().is_some_and(|s| s == "1")
                && fields.get(1).is_some_and(|s| s == &format!("{MONSTER},-10")))
    });
    assert!(heal.is_some_and(|h| hit.is_some_and(|d| h < d)));
}

#[test]
fn effect_787_casts_the_stored_level_when_the_buff_ends() {
    let (g, mut fight) = started();
    let cell = along(&g, 200, 1, 1);
    set_cell(&mut fight, MONSTER, cell);
    set_cell(&mut fight, MONSTER - 1, along(&g, 200, 3, 6));
    let table = SpellTable::parse("427:1:3:1:1:0:787,9,1,1,0,0d0+0\n9:1:0:0:0:0:89,50,-1,0,0,0d0+50\n").unwrap();
    let known = [Starting { spell: 427, level: 1, place: 1 }];
    fight.cast(1, &g, 427, cell, &table, &known);
    for id in [1, MONSTER] {
        let f = fight.fighters.iter_mut().find(|f| f.id == id).unwrap();
        f.life = 200;
        f.max_life = 200;
    }
    fight.current = fight.order.iter().position(|&id| id == MONSTER).unwrap();
    fight.end_turn_buffs_on(MONSTER, Some(&g));
    assert_eq!((life_of(&fight, 1), life_of(&fight, MONSTER)), (100, 100));
}

#[test]
fn effect_1002_places_the_glyph_and_moves_the_caster() {
    let (g, mut fight) = started();
    let cell = along(&g, 200, 1, 2);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
    set_cell(&mut fight, MONSTER - 1, along(&g, 200, 7, 3));
    let table = SpellTable::parse("7:1:3:1:5:0:1002,0,0\n").unwrap();
    fight.cast(1, &g, 7, cell, &table, &known7());
    assert_eq!(fight.cell_of(1), cell);
    assert!(fight.glyphs.iter().any(|glyph| glyph.cell == cell && glyph.size == 0 && glyph.duration == 100));
}

#[test]
fn effect_1071_reacts_to_an_element_when_buff_214_is_on() {
    let (g, mut fight) = started();
    let cell = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, cell);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().template = Some(1071);
    fight.add_buff(MONSTER, 1, 214, 1, 1, 9);
    let table = SpellTable::parse("7:1:3:1:1:0:99,5,5\n").unwrap();
    let out = fight.cast(1, &g, 7, cell, &table, &known7());
    let stored: Vec<_> = fight
        .fighters
        .iter()
        .find(|f| f.id == MONSTER)
        .unwrap()
        .buffs
        .iter()
        .filter(|b| b.spell == 1039)
        .map(|b| (b.effect, b.value, b.turns, b.debuffable, b.caster))
        .collect();
    assert_eq!(
        stored,
        vec![
            (218, 50, 5, false, MONSTER),
            (210, 50, 5, false, MONSTER),
            (211, 50, 5, false, MONSTER),
            (212, 50, 5, false, MONSTER)
        ]
    );
    assert!(out.iter().any(|m| matches!(
        m,
        ServerMessage::GameAction { kind: 1039, fields, .. }
            if fields.first().is_some_and(|s| s == "1") && fields.get(1).is_some_and(|s| s == &format!("{MONSTER},,1"))
    )));
}

#[test]
fn a_character_that_joins_with_more_initiative_plays_before_the_ones_already_there() {
    let g = grid();
    let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
    let mut fast = hero();
    fast.stats.add(crate::items::effect::INITIATIVE, 30);
    assert!(fight.join_hero(2, fast).is_some());
    assert!(fight.join_hero(3, hero()).is_some());
    assert_eq!(fight.order[..3], [2, 1, 3], "the fast one first; the equals keep the order they came in");
}
