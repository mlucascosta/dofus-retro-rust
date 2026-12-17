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
