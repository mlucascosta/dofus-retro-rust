//! Tests of the buffs module of the fight.

use super::*;
use crate::fight::test_support::*;

#[test]
fn a_refused_cast_with_a_message_ends_with_the_zero_ap_line_on_the_wire() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    fight.fighters[0].ap = 2;
    let out = cast_7(&mut fight, &g, &launch_table((1, 3), 0, "0:0:0:0:0"), c1);
    let wire: Vec<String> = out.iter().map(|m| m.write()).collect();
    assert_eq!(wire, vec!["Im1170;2~3".to_string(), "GA;102;1;1,-0".to_string()]);
}

#[test]
fn a_failed_cast_sends_302_spends_the_ap_and_applies_nothing() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, c1);
    fight.fighters[0].ap = 6;
    let out = cast_7(&mut fight, &g, &failing_table(1, 0), c1);
    assert!(out.contains(&game(Some(1), FightAction::SpellFailed { caster: 1, spell: 7 })));
    assert!(out.contains(&game(Some(1), FightAction::Ap { target: 1, delta: -3 })));
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300 | 301 | 100, .. })));
    assert_eq!(life_of(&fight, MONSTER), 50, "no damage");
    assert_eq!(fight.fighters[0].ap, 3, "the AP are spent");
    assert!(fight.launches(1, 7).is_empty(), "a failure writes no launch record");
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(_))), "the turn goes on");
}

#[test]
fn a_failure_that_ends_the_turn_passes_it_after_the_ap_message() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, c1);
    fight.fighters[0].ap = 6;
    let out = cast_7(&mut fight, &g, &failing_table(1, 1), c1);
    let failed = out.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: 302, .. })).unwrap();
    let finished = out.iter().position(|m| *m == ServerMessage::TurnFinished(1)).unwrap();
    assert!(failed < finished, "the failure comes before the end of the turn");
    assert_eq!(life_of(&fight, MONSTER), 50);
}

#[test]
fn a_cast_short_of_ap_is_refused_with_the_ap_left_and_the_cost() {
    let (g, mut fight) = started();
    let table = launch_table((1, 3), 0, "0:0:0:0:0");
    let c1 = next_to(&g, fight.cell_of(1));
    fight.fighters[0].ap = 2;
    assert_eq!(
        cast_7(&mut fight, &g, &table, c1),
        vec![ServerMessage::Info { code: "1170".into(), params: Some("2~3".into()) }, zero_ap(1)]
    );
}

#[test]
fn a_cell_off_the_map_is_refused_with_its_message() {
    let (g, mut fight) = started();
    let table = launch_table((1, 3), 0, "0:0:0:0:0");
    assert_eq!(
        cast_7(&mut fight, &g, &table, 100_000),
        vec![ServerMessage::Info { code: "1172".into(), params: None }, zero_ap(1)]
    );
}

#[test]
fn a_spell_needs_a_cell_of_the_map_in_range_and_the_ap_not_a_fighter_on_it() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    // an empty cell in range is a valid target (the effects choose whom they hit): the AP is spent
    assert_ne!(fight.cast(1, &g, 7, c1, &SpellTable::default(), &[]), vec![ServerMessage::ActionRefused]);
    assert_eq!(fight.fighters[0].ap, 6 - SPELL_AP);
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.fighters[0].ap = 2;
    assert_eq!(
        fight.cast(1, &g, 7, c1, &SpellTable::default(), &[]),
        vec![ServerMessage::Info { code: "1170".into(), params: Some("2~3".into()) }, zero_ap(1)],
        "not enough AP"
    );
    assert_eq!(life_of(&fight, MONSTER), 50);
}

#[test]
fn a_known_spell_costs_its_level_ap_and_hits_within_its_range_and_its_draw() {
    let table = SpellTable::parse("7:2:2:1:2:0:100,4,4\n7:1:3:1:1:0:-\n").unwrap();
    let known = [Starting { spell: 7, level: 2, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 10);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert!(out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -4 })));
    assert!(out.contains(&game(Some(1), FightAction::Ap { target: 1, delta: -2 })));
    assert!(out.contains(&game(
        Some(1),
        FightAction::SpellCast {
            caster: 1,
            spell: 7,
            cell: CellId(c1 as u16),
            animation: 0,
            level: 2,
            critical: false,
            infos: String::new(),
        }
    )));
    assert_eq!(life_of(&fight, MONSTER), 6);
    assert_eq!(fight.fighters[0].ap, 6 - 2);
}

#[test]
fn the_ap_and_mp_of_the_worn_objects_are_the_ones_of_the_turn() {
    let worn = Hero {
        life: 50,
        max_life: 50,
        ap: 9,
        mp: 5,
        prospecting: 100,
        stats: FightStats::default(),
        class_mods: Vec::new(),
        weapon: None,
        line: HeroLine::default(),
    };
    let fight = Fight::new(&grid(), 1, 200, 150, worn, &members(), &cells()).unwrap();
    let me = fight.fighters.iter().find(|f| f.id == 1).unwrap();
    assert_eq!((me.max_ap, me.max_mp), (9, 5), "the turn starts with the sheet's AP and MP");
}

#[test]
fn a_life_steal_takes_the_damage_and_gives_the_caster_half_of_it() {
    // steal of 10 water: the monster loses 10, the character (missing 20 of 50) gets 5 back
    let table = SpellTable::parse("7:1:2:1:1:0:91,10,10\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    set_life(&mut fight, 1, 30);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(life_of(&fight, MONSTER), 40);
    assert_eq!(life_of(&fight, 1), 35);
    // the damage is sent first, then the heal, as an action of the target (the game's order)
    let hit = game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 });
    let heal = game(Some(1), FightAction::Life { source: MONSTER, target: 1, delta: 5 });
    let at = out.iter().position(|m| *m == hit).expect("the damage is sent");
    assert_eq!(out[at + 1], heal);
}

#[test]
fn a_poison_does_nothing_at_the_cast_and_takes_life_at_each_turn_of_the_holder() {
    // poison of 10 water for 2 turns: nothing at the cast, then 10 at each start of the monster's turn
    let table = SpellTable::parse("7:1:2:1:1:0:96,10,10,2,0,1d1+9\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(life_of(&fight, MONSTER), 50, "no damage at the cast");
    assert!(!out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 })));
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs.len(), 1);
    fight.pass(1, &g, &table);
    assert_eq!(life_of(&fight, MONSTER), 40, "the first turn of the holder");
    fight.pass(1, &g, &table);
    assert_eq!(life_of(&fight, MONSTER), 30, "the second turn of the holder");
    // the poison has run its two turns: the third turn of the holder takes nothing more
    fight.pass(1, &g, &table);
    assert_eq!(life_of(&fight, MONSTER), 30);
    assert!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs.is_empty());
}

#[test]
fn a_poison_that_kills_the_holder_ends_its_turn_before_it_plays() {
    let table = SpellTable::parse("7:1:2:1:1:0:96,10,10,2,0,1d1+9\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 6);
    fight.cast(1, &g, 7, c1, &table, &known);
    let out = fight.pass(1, &g, &table);
    assert_eq!(life_of(&fight, MONSTER), 0, "the poison takes the 6 life left");
    assert!(
        !out.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == MONSTER)),
        "a dead fighter does not play"
    );
}

#[test]
fn a_heal_over_time_heals_at_each_turn_of_the_character_and_not_at_the_cast() {
    let table = SpellTable::parse("7:1:2:0:1:0:108,6,6,2,0,1d1+5\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    set_life(&mut fight, 1, 30);
    fight.cast(1, &g, 7, 200, &table, &known);
    assert_eq!(life_of(&fight, 1), 30, "nothing at the cast");
    fight.pass(1, &g, &table);
    assert_eq!(life_of(&fight, 1), 36, "healed at the start of the next turn");
}

#[test]
fn a_life_steal_is_cut_at_the_life_the_target_had_and_heals_no_more_than_the_missing_life() {
    let table = SpellTable::parse("7:1:2:1:1:0:95,10,10\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    // the monster has 3 life: the damage shown is 3 and the character heals half of that
    set_life(&mut fight, MONSTER, 3);
    set_life(&mut fight, 1, 49);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert!(out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -3 })));
    assert!(out.contains(&game(Some(1), FightAction::Life { source: MONSTER, target: 1, delta: 1 })));
    assert_eq!(life_of(&fight, 1), 50);

    // a fresh fight: the character misses 1 life, so a steal of 10 with the monster at 50 heals only that 1
    let (g, mut fight) = started();
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    set_life(&mut fight, 1, 49);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert!(out
        .iter()
        .any(|m| matches!(m, ServerMessage::GameAction { kind: 100, fields, .. } if fields[1] == "1,+1")));
    assert_eq!(life_of(&fight, 1), 50);
    assert_eq!(life_of(&fight, MONSTER), 40);
}

#[test]
fn a_heal_gives_an_ally_or_the_character_life_up_to_its_maximum() {
    // heal of 6 at a distance of 0 (the character's own cell), no intelligence: 6 life
    let table = SpellTable::parse("7:1:2:0:1:0:108,6,6\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    set_life(&mut fight, 1, 30);
    let out = fight.cast(1, &g, 7, 200, &table, &known);
    assert_eq!(life_of(&fight, 1), 36);
    assert!(out.contains(&game(Some(1), FightAction::Heal { source: 1, target: 1, amount: 6 })));
    // a fresh fight with 2 missing: the heal is cut at the maximum
    let (g, mut fight) = started();
    set_life(&mut fight, 1, 48);
    let out = fight.cast(1, &g, 7, 200, &table, &known);
    assert_eq!(life_of(&fight, 1), 50);
    assert!(out.contains(&game(Some(1), FightAction::Heal { source: 1, target: 1, amount: 2 })));
    // a heal aimed at an ally (target 4) on a cell with a monster: the monster is not healed, the cast still goes
    let allies = table.clone().with_targets("7:1:-:4\n").unwrap();
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 20);
    let out = fight.cast(1, &g, 7, c1, &allies, &known);
    assert_ne!(out, refused());
    assert_eq!(life_of(&fight, MONSTER), 20);
}

#[test]
fn the_target_dodge_with_wisdom_lowers_the_points_taken() {
    // the target's AP dodge is 0 in its sheet and 40 of wisdom (10 of dodge through): the chance to
    // lose a point is 5 percent, not the 50 of a raw dodge of 0 (`points_lost` reads both dodges with)
    let (_g, mut fight) = started();
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().stats.add(124, 40);
    let taken = (0..2000u64).filter(|s| fight.points_taken(1, MONSTER, 3, false, *s) > 0).count();
    assert!(taken < 400, "{taken} of 2000 casts take a point with 10 of dodge (about 14 percent)");
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().stats.add(124, -40);
    let plain = (0..2000u64).filter(|s| fight.points_taken(1, MONSTER, 3, false, *s) > 0).count();
    assert!(plain > 1500, "{plain} of 2000 casts take a point with no dodge (about 87 percent)");
}

#[test]
fn the_points_lost_are_not_capped_at_the_points_left_this_turn() {
    // 1 AP left of a total of 6 and a removal of 3 with equal dodges: the game's draw can take 2 or 3 points
    let (_g, mut fight) = started();
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    (m.max_ap, m.ap) = (6, 1);
    let lost: Vec<i64> = (0..200u64).map(|s| fight.points_taken(1, MONSTER, 3, false, s)).collect();
    assert!(lost.iter().all(|&l| (0..=3).contains(&l)));
    assert!(lost.iter().any(|&l| l >= 2), "no draw takes more than 1 of the 1 AP left");
}

#[test]
fn the_chance_to_lose_a_point_uses_the_total_points_not_the_ones_left() {
    // the target has its full total of 6 AP and MP but 1 left this turn: the game reads and
    // (base plus buffs), so a point is lost about half the time with equal dodges (`pts / max` is 1)
    for mp in [false, true] {
        let (_g, mut fight) = started();
        let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        (m.max_ap, m.max_mp, m.ap, m.mp) = (6, 6, 1, 1);
        let taken = (0..2000u64).filter(|s| fight.points_taken(1, MONSTER, 1, mp, *s) > 0).count();
        assert!(taken > 700, "{taken} of 2000 casts take a point from 1 left of a total of 6 (about 1000 expected)");
    }
}

#[test]
fn a_damage_and_a_heal_in_one_cast_hit_the_enemy_and_heal_the_caster() {
    // damage 4 on the enemy (target 1, enemies) and heal 6 on the caster (target 32, the caster); both one cell
    let table = SpellTable::parse("7:1:2:1:1:0:96,4,4|108,6,6\n").unwrap().with_targets("7:1:-:1,32\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    set_life(&mut fight, 1, 30);
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 7, c1, &table, &known);
    assert!(life_of(&fight, MONSTER) < 50, "the enemy is hit");
    assert_eq!(life_of(&fight, 1), 36, "the caster is healed in the same cast");
}

#[test]
fn an_ap_steal_gives_the_target_a_buff_of_the_points_and_the_caster_its_points_now() {
    // the game: the target's loss is a buff of 101 (it leaves at the target's next turn), the caster gets the
    // points at once (it is its turn) and a buff of 111 with 0 turns stored as 1
    let table = SpellTable::parse("7:1:2:1:1:0:84,3,3\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    let lost = mp_buffs_effect(&fight, MONSTER, 101).map_or(0, |b| b.1);
    assert!((0..=3).contains(&lost), "the spell takes at most its 3 points");
    assert_eq!(ap_of(&fight, MONSTER), 6, "the target keeps its AP until its next turn");
    assert_eq!(ap_of(&fight, 1), 6 - 2 + lost);
    if lost > 0 {
        assert!(out.contains(&ServerMessage::FightBuff(BuffPacket {
            effect: 101,
            target: MONSTER,
            fields: vec![lost.to_string(), "".into(), "".into(), "".into()],
            duration: 1,
            spell: 7,
        })));
        let loss =
            game(Some(1), FightAction::Points { kind: 101, actor: 1, target: MONSTER, delta: -lost, turns: Some(0) });
        let gain = game(Some(1), FightAction::Buff { effect: 111, caster: 1, target: 1, value: lost, turns: 1 });
        assert!(out.contains(&loss) && out.contains(&gain));
    }
}

#[test]
fn a_target_with_no_ap_loses_none_and_the_spell_says_what_was_dodged() {
    let table = SpellTable::parse("7:1:2:1:1:0:84,3,3\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ap = 0;
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(ap_of(&fight, MONSTER), 0);
    assert_eq!(ap_of(&fight, 1), 6 - 2);
    assert!(out.contains(&game(Some(1), FightAction::Dodged { kind: 308, actor: 1, target: MONSTER, points: 3 })));
}

#[test]
fn an_mp_steal_gives_the_target_a_buff_of_127_and_the_caster_a_buff_of_128_with_the_spell_turns() {
    let table = SpellTable::parse("7:1:2:1:1:0:77,2,2\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    let lost = mp_buffs_effect(&fight, MONSTER, 127).map_or(0, |b| b.1);
    assert!((0..=2).contains(&lost));
    assert_eq!(mp_of(&fight, MONSTER), 3, "the target keeps its MP until its next turn");
    assert_eq!(mp_of(&fight, 1), 3 + lost);
    assert_eq!(ap_of(&fight, 1), 6 - 2, "an MP steal costs AP only once");
    if lost > 0 {
        let loss =
            game(Some(1), FightAction::Points { kind: 127, actor: 1, target: MONSTER, delta: -lost, turns: Some(0) });
        let gain = game(Some(1), FightAction::Buff { effect: 128, caster: 1, target: 1, value: lost, turns: 1 });
        assert!(out.contains(&loss) && out.contains(&gain));
    }
}

#[test]
fn a_steal_that_takes_points_writes_the_game_messages_for_both_fighters() {
    let (_g, mut fight) = started();
    for mp in [false, true] {
        let seed =
            (0..500u64).find(|s| fight.points_taken(1, MONSTER, 3, mp, *s) > 0).expect("a seed that takes points");
        let lost = fight.points_taken(1, MONSTER, 3, mp, seed);
        let (loss_kind, gain_kind) = if mp { (127, 128) } else { (101, 111) };
        let before_caster = if mp { mp_of(&fight, 1) } else { ap_of(&fight, 1) };
        let before_target = if mp { mp_of(&fight, MONSTER) } else { ap_of(&fight, MONSTER) };
        let out = fight.steal_points(1, MONSTER, 3, seed, 1, mp, 2, 7);
        assert_eq!(
            if mp { mp_of(&fight, MONSTER) } else { ap_of(&fight, MONSTER) },
            before_target,
            "no points leave the target now"
        );
        // the spell 7 is one of the spells of the list 1, 4, 5, 6, 7, 14, 18, 20: cast on someone else, the buff
        // gets one turn more when stored, and the GIE announces one turn less
        assert!(mp_buffs_effect(&fight, MONSTER, loss_kind).is_some_and(|b| b.1 == lost && b.2 == 3));
        assert!(out.contains(&ServerMessage::FightBuff(BuffPacket {
            effect: loss_kind as i32,
            target: MONSTER,
            fields: vec![lost.to_string(), "".into(), "".into(), "".into()],
            duration: 2,
            spell: 7,
        })));
        assert!(out.contains(&game(
            Some(1),
            FightAction::Points { kind: loss_kind as i32, actor: 1, target: MONSTER, delta: -lost, turns: Some(2) },
        )));
        // the caster's buff stores the spell's turns (2) plus one for itself on an MP steal, and 0 plus one on an AP steal
        let stored = if mp { 3 } else { 1 };
        assert!(out.contains(&game(
            Some(1),
            FightAction::Buff { effect: gain_kind, caster: 1, target: 1, value: lost, turns: stored },
        )));
        if fight.is_active(1) {
            let after = if mp { mp_of(&fight, 1) } else { ap_of(&fight, 1) };
            assert_eq!(after, before_caster + lost, "the caster gets its points now when it is its turn");
        }
    }
}

#[test]
fn an_mp_removal_of_one_turn_is_a_buff_announced_but_read_from_the_next_turn() {
    let table = SpellTable::parse("7:1:2:1:1:0:127,2,2,1,0,0d0+0\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    let buffs = mp_buffs(&fight, MONSTER);
    let taken = buffs.first().map_or(0, |b| b.1);
    assert!((0..=2).contains(&taken));
    assert_eq!(mp_of(&fight, MONSTER), 3, "the MP of the game is not taken at once by 127");
    if taken > 0 {
        assert_eq!(buffs, vec![(127, taken, 1)]);
        assert_eq!(fight.buff_points(MONSTER, true), -taken);
        let loss = game(
            Some(1),
            FightAction::Points { kind: 127, actor: MONSTER, target: MONSTER, delta: -taken, turns: None },
        );
        assert!(out.contains(&loss));
    }
    assert_eq!(mp_of(&fight, 1), 3, "the character keeps its MP: a removal takes none from the caster");
    assert_eq!(ap_of(&fight, 1), 6 - 2);
    let dodged = 2 - taken;
    if dodged > 0 {
        assert!(
            out.contains(&game(Some(1), FightAction::Dodged { kind: 309, actor: 1, target: MONSTER, points: dodged }))
        );
    }
}

#[test]
fn an_mp_removal_of_more_turns_is_a_buff_and_leaves_the_current_mp() {
    let table = SpellTable::parse("7:1:2:1:1:0:127,2,2,3,0,0d0+0\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    let buffs = mp_buffs(&fight, MONSTER);
    let lost = buffs.first().map_or(0, |b| b.1);
    assert!((0..=2).contains(&lost));
    if lost > 0 {
        assert_eq!(buffs, vec![(127, lost, 3)]);
    }
    assert_eq!(mp_of(&fight, MONSTER), 3, "a buff of 3 turns takes nothing from the current MP now");
    assert!(!out.contains(&game(
        Some(1),
        FightAction::Points { kind: 127, actor: MONSTER, target: MONSTER, delta: -lost, turns: None }
    )));
}

#[test]
fn an_ap_removal_takes_points_from_the_target_only_and_the_character_keeps_its_ap() {
    let table = SpellTable::parse("7:1:2:1:1:0:101,2,2\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    let buffs = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs.clone();
    let lost = buffs.first().map_or(0, |b| b.value);
    assert!((0..=2).contains(&lost));
    assert_eq!(ap_of(&fight, MONSTER), 6, "the fighter whose turn it is not stays: the loss is its buff");
    assert_eq!(ap_of(&fight, 1), 6 - 2);
    if lost > 0 {
        assert_eq!(buffs[0].effect, 101);
        assert_eq!(buffs[0].turns, -1, "a 0-turn loss of a monster lasts the fight (the game)");
        assert!(out.contains(&game(
            Some(1),
            FightAction::Points { kind: 101, actor: MONSTER, target: MONSTER, delta: -lost, turns: None }
        )));
    }
}

#[test]
fn an_mp_gain_on_oneself_is_a_buff_and_raises_the_mp_of_the_turn_at_once() {
    let table = SpellTable::parse("7:1:2:0:0:0:128,2,2,3,0,0d0+0\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let out = fight.cast(1, &g, 7, 200, &table, &known);
    assert_eq!(mp_of(&fight, 1), 3 + 2);
    assert_eq!(mp_buffs(&fight, 1), vec![(128, 2, 4)], "3 turns, one more for the caster's own buff");
    assert!(
        out.contains(&game(Some(1), FightAction::Points { kind: 128, actor: 1, target: 1, delta: 2, turns: Some(4) }))
    );
}

#[test]
fn an_mp_gain_on_an_ally_is_only_a_buff_and_does_not_raise_its_mp_at_once() {
    // spec 44 §67: the game raises the MP of the turn only when the target is the caster
    let (_g, mut fight) = started();
    let before = mp_of(&fight, MONSTER);
    fight.gain_mp(1, MONSTER, 2, 3, 7, 1);
    assert_eq!(mp_of(&fight, MONSTER), before, "the ally's MP went up at once");
    assert!(mp_buffs(&fight, MONSTER).iter().any(|b| b.0 == 128 && b.1 == 2), "the ally got no MP buff");
}

#[test]
fn the_buffs_of_the_points_add_to_the_sheet_at_the_turn_start() {
    let (_g, mut fight) = started();
    fight.add_buff(MONSTER, 1, 127, 2, 2, 900);
    fight.add_buff(MONSTER, 1, 101, 1, 2, 900);
    fight.add_buff(MONSTER, 1, 128, 1, 2, 900);
    assert_eq!(fight.buff_points(MONSTER, true), 1 - 2);
    assert_eq!(fight.buff_points(MONSTER, false), -1);
    assert_eq!(fight.buff_points(1, false), 0, "a fighter with no buffs has its sheet points");
}

#[test]
fn a_buff_on_oneself_is_announced_with_one_more_turn_and_raises_the_damage() {
    // spell 8: intelligence +40 for 3 turns on the caster's own cell; spell 9: fire 10 on an enemy
    let table = SpellTable::parse("8:1:2:0:0:0:126,40,40,3,0,0d0+40\n9:1:2:1:1:0:99,10,10\n").unwrap();
    let known = [Starting { spell: 8, level: 1, place: 1 }, Starting { spell: 9, level: 1, place: 2 }];
    let (g, mut fight) = started();
    let out = fight.cast(1, &g, 8, 200, &table, &known);
    let buff = FightAction::Buff { effect: 126, caster: 1, target: 1, value: 40, turns: 4 };
    assert!(out.contains(&game(Some(1), buff)), "{out:?}");
    assert_eq!(fight.total_stats(1).effect(formulas::id::INTELLIGENCE), 40);
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 40);
    fight.cast(1, &g, 9, c1, &table, &known);
    assert_eq!(life_of(&fight, MONSTER), 26, "10 * 1.4 = 14");
}

#[test]
fn a_buff_spell_takes_any_living_fighter_on_its_cell() {
    let table = SpellTable::parse("8:1:2:1:1:0:157,10,10,2,0,0d0+10\n").unwrap();
    let known = [Starting { spell: 8, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 8, c1, &table, &known);
    // a loss of strength on a monster: no extra turn (not cast on oneself)
    let buff = FightAction::Buff { effect: 157, caster: 1, target: MONSTER, value: 10, turns: 2 };
    assert!(out.contains(&game(Some(1), buff)));
    assert_eq!(fight.total_stats(MONSTER).effect(formulas::id::STRENGTH), -10);
}

#[test]
fn buffs_count_down_at_the_end_of_the_wearer_turn_and_go_at_zero() {
    let (_, mut fight) = started();
    fight.add_buff(1, 1, 126, 40, 2, 900); // on oneself: 3
    fight.add_buff(MONSTER, 1, 157, 10, 2, 900); // on a monster: 2
    fight.end_turn_buffs(1);
    fight.end_turn_buffs(1);
    assert_eq!(fight.fighters[0].buffs.len(), 1);
    assert_eq!(fight.fighters[1].buffs[0].turns, 2, "the monster's buff waits for the monster's turns");
    fight.end_turn_buffs(1);
    assert!(fight.fighters[0].buffs.is_empty());
    fight.end_turn_buffs(MONSTER);
    fight.end_turn_buffs(MONSTER);
    assert!(fight.fighters[1].buffs.is_empty());
}

#[test]
fn an_armour_takes_damage_off_and_is_announced_before_the_life() {
    let table = SpellTable::parse("9:1:2:1:1:0:97,20,20\n").unwrap();
    let known = [Starting { spell: 9, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 40);
    // an armour of 10 that counts for every element, with the monster's own characteristics (none): 10
    fight.add_buff(MONSTER, MONSTER, 265, 10, 2, 900);
    let out = fight.cast(1, &g, 9, c1, &table, &known);
    assert_eq!(life_of(&fight, MONSTER), 30);
    let armour = game(Some(1), FightAction::Armour { caster: 1, target: MONSTER, amount: 10 });
    let life = game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 });
    let at = out.iter().position(|m| *m == armour).expect("the armour is announced");
    assert_eq!(out[at + 1], life);
    // a fire armour (spell 1) does not count against earth
    let (g, mut fight) = started();
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 40);
    fight.add_buff(MONSTER, MONSTER, 265, 10, 2, 1);
    fight.cast(1, &g, 9, c1, &table, &known);
    assert_eq!(life_of(&fight, MONSTER), 20);
}

#[test]
fn an_unbewitch_takes_off_the_debuffable_buffs_and_keeps_the_others() {
    let (_g, mut fight) = started();
    fight.add_buff(MONSTER, 1, 126, 10, 3, 115);
    fight.add_buff(MONSTER, 1, 126, 5, 3, 431);
    fight.add_buff(MONSTER, 1, 126, 7, 3, 52);
    fight.add_buff(MONSTER, 1, 127, 2, 3, 900);
    let out = fight.unbewitch(1, MONSTER, 1);
    let left: Vec<(u32, i64, u32)> = fight
        .fighters
        .iter()
        .find(|f| f.id == MONSTER)
        .unwrap()
        .buffs
        .iter()
        .map(|b| (b.effect, b.value, b.spell))
        .collect();
    assert_eq!(left, vec![(126, 5, 431), (127, 2, 900)], "the 127 of another spell cannot be taken off");
    assert_eq!(out, vec![game(Some(1), FightAction::Unbewitch { caster: 1, target: MONSTER })]);
}

#[test]
fn the_debuffable_flag_follows_the_game_add_buff_rules() {
    let (_g, mut fight) = started();
    // a listed spell makes any effect debuffable
    assert!(fight.add_buff(1, 1, 126, 5, 2, 115).debuffable);
    // the losses 101 and 127 are debuffable only when a listed spell put them
    assert!(!fight.add_buff(1, 1, 101, 5, 2, 900).debuffable);
    assert!(fight.add_buff(1, 1, 101, 5, 2, 1).debuffable);
    assert!(!fight.add_buff(1, 1, 127, 5, 2, 900).debuffable);
    assert!(fight.add_buff(1, 1, 127, 5, 2, 127).debuffable);
    // the effects 606, 607, 608, 609, 611, 125 and 114 are debuffable whatever the spell
    for effect in [606, 607, 608, 609, 611, 125, 114] {
        assert!(fight.add_buff(1, 1, effect, 5, 2, 900).debuffable, "effect {effect}");
    }
    // the effect 293 never is, not even with a listed spell
    assert!(!fight.add_buff(1, 1, 293, 5, 2, 1).debuffable);
    assert!(!fight.add_buff(1, 1, 293, 5, 2, 900).debuffable);
    // any other effect takes the caller's flag, which the callers we read pass as true
    assert!(fight.add_buff(1, 1, 126, 5, 2, 900).debuffable);
}

#[test]
fn an_unbewitch_on_oneself_undoes_an_ap_loss_put_back_and_says_it() {
    let (_g, mut fight) = started();
    fight.add_buff(1, 1, 168, 2, 3, 900);
    let out = fight.unbewitch(1, 1, 1);
    assert_eq!(ap_of(&fight, 1), 6 + 2, "the 168 loss is taken off: the AP goes up by it");
    assert!(out.contains(&game(Some(1), FightAction::Points { kind: 111, actor: 1, target: 1, delta: 2, turns: None })));
    assert!(fight.fighters[0].buffs.is_empty());
}

#[test]
fn a_vitality_buff_adds_to_life_and_maximum_life_and_goes_back_when_it_ends() {
    let (_g, mut fight) = started();
    let (life, max) = (life_of(&fight, 1), fight.fighters[0].max_life);
    fight.add_buff(1, MONSTER, 125, 20, 1, 900);
    assert_eq!((life_of(&fight, 1), fight.fighters[0].max_life), (life + 20, max + 20));
    fight.end_turn_buffs(1);
    assert_eq!((life_of(&fight, 1), fight.fighters[0].max_life), (life, max));
}

#[test]
fn a_vitality_buff_cast_again_by_the_same_spell_adds_to_the_first_and_each_goes_with_its_own_turns() {
    let (_g, mut fight) = started();
    let (life, max) = (life_of(&fight, 1), fight.fighters[0].max_life);
    fight.add_buff(1, 1, 125, 20, 1, 155);
    fight.add_buff(1, 1, 125, 30, 3, 155);
    assert_eq!(fight.fighters[0].buffs.len(), 2, "the second buff does not replace the first");
    assert_eq!((life_of(&fight, 1), fight.fighters[0].max_life), (life + 50, max + 50), "no cap: the values add");
    fight.end_turn_buffs(1);
    fight.end_turn_buffs(1);
    assert_eq!((life_of(&fight, 1), fight.fighters[0].max_life), (life + 30, max + 30), "only the first has ended");
}

#[test]
fn the_life_saved_after_the_fight_leaves_out_the_vitality_buffs() {
    let (_g, mut fight) = started();
    let life = life_of(&fight, 1);
    fight.add_buff(1, 1, 125, 20, 5, 900);
    assert_eq!(fight.hero_life(1), life);
}

#[test]
fn a_characteristic_steal_gives_the_loss_to_the_target_and_the_gain_to_the_caster() {
    let table = SpellTable::parse("8:1:2:1:1:0:271,15,15,2,0,0d0+15\n").unwrap();
    let known = [Starting { spell: 8, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 8, c1, &table, &known);
    assert_eq!(fight.total_stats(MONSTER).effect(formulas::id::STRENGTH), -15);
    assert_eq!(fight.total_stats(1).effect(formulas::id::STRENGTH), 15);
    let gain = FightAction::Buff { effect: 118, caster: 1, target: 1, value: 15, turns: 3 };
    assert!(out.contains(&game(Some(1), gain)));
}

#[test]
fn the_gie_duration_is_the_stored_turns_after_the_local_changes_of_add_buff() {
    assert_eq!(local_buff_turns(3, 1, 1, 126, 900), 2, "a buff on oneself loses one turn in the GIE");
    assert_eq!(local_buff_turns(3, 1, 2, 126, 900), 3, "a buff on another fighter keeps its turns");
    assert_eq!(local_buff_turns(2, 1, 2, 126, 1), 1, "a shield spell cast on someone else loses one turn");
    assert_eq!(local_buff_turns(2, 1, 1, 950, 900), 2, "effect 950 has no local change");
    assert_eq!(local_buff_turns(2, 1, 1, 126, 446), 2, "spell 446 has no local change");
    assert_eq!(local_buff_turns(2, 1, 1, 101, 101), 1, "spell 101 takes one turn off when not 0");
    assert_eq!(local_buff_turns(0, 1, 1, 101, 101), 0, "spell 101 keeps 0");
}

#[test]
fn a_plain_buff_on_oneself_announces_a_gie_with_the_turns_left_after_the_local_change() {
    let (_g, mut fight) = started();
    let e = spells::Effect { turns: 2, ..spells::Effect::new(126, 40, 40) };
    let out = fight.buff_effect(1, 1, &e, 40, 900, 7);
    assert!(out.contains(&game(Some(7), FightAction::Buff { effect: 126, caster: 1, target: 1, value: 40, turns: 3 })));
    let gie = BuffPacket {
        effect: 126,
        target: 1,
        fields: vec!["40".into(), "".into(), "".into(), "".into()],
        duration: 2,
        spell: 900,
    };
    assert!(out.contains(&ServerMessage::FightBuff(gie)));
}

#[test]
fn the_79_with_chance_100_turns_the_damage_into_a_heal_capped_at_the_missing_life() {
    let (_g, mut fight) = started();
    monster_with_life(&mut fight, 40);
    fight.put_reacting(1, MONSTER, &line_79(1, 2, 100), 900);
    let (raw, _) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
    // the heal is the damage times 2 (20), cut at the life missing (10) at the hit
    assert_eq!(raw, -10, "the heal is the damage times the heal factor, cut at the life missing");
    let taken = fight.take_life(MONSTER, raw);
    assert_eq!(taken, -10, "the life is healed by that much");
    assert_eq!(life_of(&fight, MONSTER), 50);
}

#[test]
fn the_79_heal_is_not_above_the_missing_life_when_only_a_little_is_missing() {
    let (_g, mut fight) = started();
    monster_with_life(&mut fight, 45);
    fight.put_reacting(1, MONSTER, &line_79(1, 2, 100), 900);
    let (raw, _) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
    assert_eq!(fight.take_life(MONSTER, raw), -5);
    assert_eq!(life_of(&fight, MONSTER), 50);
}

#[test]
fn a_79_with_turns_gives_a_buff_of_value_minus_one_and_a_79_without_turns_gives_none() {
    let table = SpellTable::parse("7:1:2:1:1:0:79,3,2,3,0,1d1+0|96,10,10\n").unwrap();
    let no_turns = SpellTable::parse("7:1:2:1:1:0:79,3,2,0,0,1d1+0|96,10,10\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    fight.cast(1, &g, 7, c1, &table, &known);
    let buff = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs.iter().find(|b| b.effect == 79).cloned();
    // the game's count of turns (add_buff) may add one on the way: only the value and that it lasts are checked
    assert!(buff.is_some_and(|b| b.value == -1 && b.turns > 0), "a 79 with turns puts a buff of -1");
    assert_eq!(life_of(&fight, MONSTER), 20, "the cast's damage of 10 is multiplied by 3 on the way");

    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    fight.cast(1, &g, 7, c1, &no_turns, &known);
    let has = fight.fighters.iter().any(|f| f.id == MONSTER && f.buffs.iter().any(|b| b.effect == 79));
    assert!(!has, "a 79 with no turns puts no buff");
    assert_eq!(life_of(&fight, MONSTER), 40, "and the damage is not multiplied");
}

#[test]
fn the_788_gives_half_the_damage_of_a_character_as_a_buff_of_5_turns_and_stops_at_the_cap() {
    let (_g, mut fight) = started();
    monster_with_life(&mut fight, 50);
    fight.put_reacting(1, MONSTER, &line_788(118, 8), 900);
    let (raw, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
    assert_eq!(raw, 10, "the 788 does not change the damage");
    let gain = game(Some(1), FightAction::Buff { effect: 118, caster: 1, target: MONSTER, value: 5, turns: 5 });
    assert!(out.contains(&gain), "the characteristic goes up by the half of the damage");
    assert_eq!(fight.punishment_of(MONSTER, 118), 5);
    let (_, again) = fight.on_hit_buffs(1, MONSTER, 7, 2, 900, 10);
    let capped = game(Some(2), FightAction::Buff { effect: 118, caster: 1, target: MONSTER, value: 3, turns: 5 });
    assert!(again.contains(&capped), "the second gain is cut to the cap of 8 less the 5 already given");
    assert_eq!(fight.punishment_of(MONSTER, 118), 8);
    let (_, third) = fight.on_hit_buffs(1, MONSTER, 7, 3, 900, 10);
    assert!(third.is_empty(), "at the cap nothing is gained");
    assert_eq!(fight.punishment_of(MONSTER, 118), 8);
}

#[test]
fn the_788_with_a_cast_puts_its_buff_and_the_damage_of_the_same_cast_gives_the_gain() {
    let table = SpellTable::parse("7:1:2:1:1:0:788,118,8,4,0,1d1+0|96,10,10\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(life_of(&fight, MONSTER), 40);
    assert_eq!(fight.punishment_of(MONSTER, 118), 5);
    let gain = game(Some(1), FightAction::Buff { effect: 118, caster: 1, target: MONSTER, value: 5, turns: 5 });
    let hit = game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 });
    assert!(
        out.iter().position(|m| *m == gain) < out.iter().position(|m| *m == hit),
        "the gain comes before the life is taken"
    );
}

#[test]
fn passing_the_turn_counts_down_the_character_buffs() {
    let (g, mut fight) = started();
    let table = SpellTable::default();
    fight.add_buff(1, 1, 126, 40, 1, 900); // 2 turns
    fight.pass(1, &g, &table);
    assert_eq!(fight.fighters[0].buffs[0].turns, 1);
}

#[test]
fn the_low_life_helper_picks_by_life_and_returns_the_map_order_of_the_game() {
    let (_g, mut fight) = started();
    // the two monsters are the foes of the character: MONSTER (-2000) at 10 life, the ally (-2001) at 30
    let ally = FIRST_MONSTER_ID - 1;
    set_life(&mut fight, MONSTER, 10);
    set_life(&mut fight, ally, 30);
    // the walk picks -2000 first (less life), but the map hands out -2001 first (bucket 0 before bucket 15)
    assert_eq!(fight.foes_low_life_first(1), vec![ally, MONSTER]);
    // equal life: the first in the walk of the map wins the pick; the walk is by bucket too
    set_life(&mut fight, ally, 10);
    assert_eq!(fight.foes_low_life_first(1), vec![ally, MONSTER]);
}

#[test]
fn the_heal_goes_to_the_hurt_ally_with_the_lowest_share_first() {
    let (g, mut fight) = started();
    let table = healing_monster(&mut fight);
    let mut low = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().clone();
    low.id = FIRST_MONSTER_ID - 7;
    fight.fighters.push(low);
    for f in fight.fighters.iter_mut().filter(|f| f.team == 1 && f.id != MONSTER) {
        f.max_life = 60;
    }
    set_cell(&mut fight, FIRST_MONSTER_ID - 1, g.neighbor(300, 5, true));
    set_life(&mut fight, FIRST_MONSTER_ID - 1, 30); // half of its life
    set_cell(&mut fight, FIRST_MONSTER_ID - 7, next_to(&g, 300));
    set_life(&mut fight, FIRST_MONSTER_ID - 7, 12); // a fifth of its life
    set_cell(&mut fight, MONSTER, 300);
    let mut out = Vec::new();
    assert!(fight.heal_if_possible(&g, &table, MONSTER, false, 95, 1, &mut out));
    assert_eq!(life_of(&fight, FIRST_MONSTER_ID - 7), 22, "the lowest share is healed by 10");
    assert_eq!(life_of(&fight, FIRST_MONSTER_ID - 1), 30, "the other ally is left alone");
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().ap, 4, "2 AP paid");
}

#[test]
fn a_range_zero_attack_without_ap_is_not_in_the_list() {
    let (g, mut fight, table) = range_zero_fight();
    let next = g.neighbor(200, 3, true);
    set_cell(&mut fight, MONSTER, next);
    set_mp_ap(&mut fight, MONSTER, 3, 0);
    assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 7, level: 1 }));
}

#[test]
fn the_middle_of_a_heal_jet_is_the_games_middle_of_the_dice() {
    // 2d6+0: the game's middle is 3 per die, 6 (not the mean of 2 and 12, 7); 1d5+6 is 9 either way
    let dice = |count, faces, add| Some(spells::Dice { count, faces, add });
    let two_d6 = spells::Effect { dice: dice(2, 6, 0), ..spells::Effect::new(108, 2, 12) };
    assert_eq!(heal_influence(&[two_d6]), 600);
    let one_d5 = spells::Effect { dice: dice(1, 5, 6), ..spells::Effect::new(108, 7, 11) };
    assert_eq!(heal_influence(&[one_d5]), 900);
}

#[test]
fn the_end_of_the_buff_shows_the_fighter_with_the_caster_of_the_buff_as_actor() {
    let table = SpellTable::parse("9:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n").unwrap();
    let known = [Starting { spell: 9, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 9, c1, &table, &known);
    assert!(fight.end_turn_buffs(MONSTER).is_empty(), "still hidden after one turn");
    assert!(hidden(&fight, MONSTER));
    let out = fight.end_turn_buffs(MONSTER);
    assert_eq!(
        out,
        vec![
            game(None, FightAction::Invisibility { actor: 1, target: MONSTER, turns: 0 }),
            ServerMessage::FightCells(vec![(MONSTER, CellId(c1 as u16))]),
        ]
    );
    assert!(!hidden(&fight, MONSTER));
}

#[test]
fn an_ap_gain_is_a_buff_and_raises_the_ap_of_the_caster_at_once() {
    let (_g, mut fight) = started();
    let before = ap_of(&fight, 1);
    let out = fight.gain_ap(1, 1, 3, 2, 115, 1);
    assert_eq!(ap_of(&fight, 1), before + 3, "the caster's turn gets the points");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].write(), "GA1;111;1;1,+3,3");
    let ally = ap_of(&fight, MONSTER);
    fight.gain_ap(1, MONSTER, 3, 2, 115, 1);
    assert_eq!(ap_of(&fight, MONSTER), ally, "another fighter gets it at its turn, from the buff");
    assert_eq!(fight.buff_points(MONSTER, false), 3);
}

#[test]
fn the_undodgeable_losses_of_ap_and_mp_are_buffs_and_cut_the_fighter_in_turn_at_once() {
    let (_g, mut fight) = started();
    let (ap, mp) = (ap_of(&fight, 1), mp_of(&fight, 1));
    let out = fight.lose_points(MONSTER, 1, 2, 3, 115, false, 1);
    fight.lose_points(MONSTER, 1, 1, 3, 115, true, 1);
    assert_eq!((ap_of(&fight, 1), mp_of(&fight, 1)), (ap - 2, mp - 1));
    assert_eq!(out[0].write(), "GA1;168;1;1,-2");
    assert_eq!((fight.buff_points(1, false), fight.buff_points(1, true)), (-2, -1));
    let waiting = (ap_of(&fight, MONSTER), mp_of(&fight, MONSTER));
    fight.lose_points(1, MONSTER, 2, 3, 115, false, 1);
    assert_eq!(ap_of(&fight, MONSTER), waiting.0, "a fighter out of turn loses them at its next turn");
    assert_eq!(fight.buff_points(MONSTER, false), -2);
}
