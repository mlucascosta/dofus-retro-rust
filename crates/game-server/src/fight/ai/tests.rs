//! Tests of the ai module of the fight.

use super::*;
use crate::fight::test_support::*;

use crate::monsters::Look;

#[test]
fn monsters_take_a_cell_of_the_second_team_with_the_life_of_their_sheet() {
    let fight = Fight::new(&grid(), 1, 200, 150, hero(), &members(), &cells()).unwrap();
    let monsters: Vec<_> = fight.fighters[1..].iter().map(|f| (f.id, f.team, f.life, f.cell)).collect();
    assert_eq!(monsters.len(), 2);
    assert_eq!(monsters[0], (FIRST_MONSTER_ID, 1, 50, fight.places[1][0]));
    assert_eq!(monsters[1], (FIRST_MONSTER_ID - 1, 1, 60, fight.places[1][1]));
}

#[test]
fn a_monster_walk_away_from_a_foe_meets_the_same_sure_tackle() {
    // monster agility 0 against the character's 30: the chance is -7, so every draw tackles (spec 47 §21)
    let (g, mut fight, from, away) = monster_next_to_hero(0, 30);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ap = 50;
    let mp = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().mp;
    let mut out = Vec::new();
    assert!(!fight.walk_steps(&g, MONSTER, 7, &mut out, vec![away]), "a cut walk is not a move");
    assert_eq!(
        out,
        vec![
            monster_tackle_packet(104, ""),
            monster_tackle_packet(129, &format!("{MONSTER},-{mp}")),
            monster_tackle_packet(102, &format!("{MONSTER},-3"))
        ]
    );
    let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert_eq!((m.cell, m.mp, m.ap), (from, 0, 47), "it does not move, its MP goes to 0, 50 AP less 3");
}

#[test]
fn a_monster_whose_tackle_chance_never_draws_walks_on() {
    // monster agility 100 against 0: the chance is 150, above any draw of 0 to 99
    let (g, mut fight, _from, away) = monster_next_to_hero(100, 0);
    let mut out = Vec::new();
    assert!(fight.walk_steps(&g, MONSTER, 7, &mut out, vec![away]));
    assert!(matches!(out[0], ServerMessage::Movement { action: 7, actor: MONSTER, .. }), "{out:?}");
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. })));
}

#[test]
fn a_monster_is_tackled_exactly_when_the_seeded_draw_passes_the_chance() {
    // both agilities 0: the chance is 50, so a draw of 51 to 99 tackles and a draw of 0 to 50 does not
    let (mut tackled, mut passed) = (0, 0);
    for seed in 1..=60u64 {
        let (g, mut fight, _from, away) = monster_next_to_hero(0, 0);
        fight.seed = seed;
        let draw = (roll(seed ^ TACKLE_SALT ^ u64::from(fight.actions), 0) % 100) as i64;
        let mut out = Vec::new();
        let moved = fight.walk_steps(&g, MONSTER, 7, &mut out, vec![away]);
        let did_tackle = out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. }));
        assert_eq!(did_tackle, draw > 50, "seed {seed}, draw {draw}");
        assert_eq!(moved, !did_tackle, "seed {seed}");
        if did_tackle {
            tackled += 1;
        } else {
            passed += 1;
        }
    }
    assert!(tackled > 0 && passed > 0, "both outcomes must come out of the seeds: {tackled} and {passed}");
}

#[test]
fn a_rooted_monster_walks_without_any_draw() {
    let (g, mut fight, _from, away) = monster_next_to_hero(0, 30);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.insert(ROOTED_STATE, 2);
    let before = fight.tackle_draws;
    let mut out = Vec::new();
    assert!(fight.walk_steps(&g, MONSTER, 7, &mut out, vec![away]));
    assert!(matches!(out[0], ServerMessage::Movement { action: 7, actor: MONSTER, .. }), "{out:?}");
    assert_eq!(fight.tackle_draws, before, "no draw for a rooted walker");
}

#[test]
fn a_rooted_or_carried_foe_of_a_monster_is_not_drawn() {
    for state in [ROOTED_STATE, CARRIED_STATE] {
        let (g, mut fight, _from, away) = monster_next_to_hero(0, 30);
        fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().states.insert(state, 2);
        let mut out = Vec::new();
        assert!(fight.walk_steps(&g, MONSTER, 7, &mut out, vec![away]), "state {state}: {out:?}");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. })), "state {state}");
    }
}

#[test]
fn a_ia102_cut_once_in_its_turn_does_not_walk_or_draw_again() {
    // the IA 102 monster has no friend: it walks away from its foe, is cut at the first step and has no MP for the rest
    let (g, mut fight, from, _away) = monster_next_to_hero(0, 30);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = IA_102;
    let before = fight.tackle_draws;
    let out = fight.pass(1, &g, &SpellTable::parse("").unwrap());
    assert_eq!(out.iter().filter(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. })).count(), 1);
    assert_eq!(fight.tackle_draws, before + 1, "one draw in the whole turn");
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::Movement { actor: MONSTER, .. })));
    let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert_eq!((m.cell, m.mp), (from, 0));
}

#[test]
fn a_carried_monster_that_walks_on_its_turn_cuts_the_link_before_its_mp_packet() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    // the monster is now on the character's cell and carried; its own walk cuts the link
    let mut out = Vec::new();
    assert!(fight.walk_steps(&g, MONSTER, 3, &mut out, vec![c1]));
    let (caster_off, target_off) = carry_packets(1, MONSTER, 3, false);
    let caster_off = match caster_off {
        ServerMessage::GameAction { kind, fields, .. } => ServerMessage::GameAction { action: None, kind, fields },
        m => m,
    };
    let target_off = match target_off {
        ServerMessage::GameAction { kind, fields, .. } => ServerMessage::GameAction { action: None, kind, fields },
        m => m,
    };
    assert!(position_in(&out, &caster_off) < position_in(&out, &target_off), "{out:?}");
    assert!(matches!(out.last(), Some(ServerMessage::GameAction { kind: 129, .. })), "the MP comes last: {out:?}");
    assert_eq!(fight.cell_of(MONSTER), c1);
}

#[test]
fn a_monster_failure_sends_302_and_applies_nothing() {
    let (g, mut fight, _) = started_with_a_melee_spell();
    let c3 = g.neighbor(200, 3, true);
    set_cell(&mut fight, MONSTER, c3);
    fight.fighters[0].mp = 0;
    fight.fighters[0].ap = 1;
    let out = fight.pass(1, &g, &monster_table(1, 0));
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 302, .. })), "GA;302");
    assert_eq!(life_of(&fight, 1), 50, "the failure hits nobody");
    assert!(fight.launches(MONSTER, 7).is_empty(), "no launch record");
}

#[test]
fn a_monster_critical_sends_300_and_301_and_hits_with_the_critical_damage() {
    let (g, mut fight, _) = started_with_a_melee_spell();
    let c3 = g.neighbor(200, 3, true);
    set_cell(&mut fight, MONSTER, c3);
    fight.fighters[0].mp = 0;
    fight.fighters[0].ap = 1;
    let out = fight.pass(1, &g, &monster_table(0, 1));
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. })), "GA;301");
    assert_eq!(life_of(&fight, 1), 40, "the critical damage of 10");
}

#[test]
fn a_monster_next_to_the_character_hits_it_and_the_turn_comes_back_restored() {
    let (g, mut fight, table) = started_with_a_melee_spell();
    let c3 = g.neighbor(200, 3, true);
    set_cell(&mut fight, MONSTER, c3);
    fight.fighters[0].mp = 0;
    fight.fighters[0].ap = 1;
    let out = fight.pass(1, &g, &table);
    assert_eq!(out[0], ServerMessage::TurnFinished(1));
    assert!(out.contains(&game(Some(1), FightAction::Life { source: MONSTER, target: 1, delta: -4 })));
    assert_eq!(life_of(&fight, 1), 46);
    assert_eq!(fight.fighters[0].ap, 6, "AP is back at the start of the turn");
    assert_eq!(fight.fighters[0].mp, 3, "MP is back at the start of the turn");
    assert_eq!(out.last(), Some(&ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS }));
}

#[test]
fn a_far_monster_walks_towards_the_character_with_its_mp() {
    let (g, mut fight) = started();
    let before = fight.cell_of(MONSTER);
    let gap = g.distance(before, 200);
    let out = fight.pass(1, &g, &SpellTable::parse("").unwrap());
    let after = fight.cell_of(MONSTER);
    assert!(after != before, "the monster stayed still");
    assert!(g.distance(after, 200) < gap);
    assert!(out.iter().any(|m| matches!(m, ServerMessage::Movement { actor: MONSTER, .. })));
}

#[test]
fn a_monster_walks_until_its_spell_reaches_its_ally_and_stops_there() {
    let (g, mut fight) = started();
    let ally = MONSTER - 1;
    let goal = fight.cell_of(ally);
    let far = free_cell_at(&g, &fight, goal, 5);
    set_cell(&mut fight, MONSTER, far);
    set_mp_ap(&mut fight, MONSTER, 5, 6);
    let mut out = Vec::new();
    assert!(fight.move_to_cast(&g, reach_table().level(30, 1).unwrap(), MONSTER, ally, 1, &mut out));
    assert_eq!(g.distance(fight.cell_of(MONSTER), goal), 2, "stops on the first cell where the spell reaches");
    assert!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().mp < 5, "the walk spent no MP");
    assert!(out.iter().any(|m| matches!(m, ServerMessage::Movement { actor: MONSTER, .. })));
}

#[test]
fn a_monster_already_in_reach_or_without_ap_does_not_walk() {
    let (g, mut fight) = started();
    let ally = MONSTER - 1;
    let goal = fight.cell_of(ally);
    let near = free_cell_at(&g, &fight, goal, 2);
    set_cell(&mut fight, MONSTER, near);
    set_mp_ap(&mut fight, MONSTER, 5, 6);
    let mut out = Vec::new();
    assert!(!fight.move_to_cast(&g, reach_table().level(30, 1).unwrap(), MONSTER, ally, 1, &mut out));
    assert_eq!(fight.cell_of(MONSTER), near);
    let far = free_cell_at(&g, &fight, goal, 5);
    set_cell(&mut fight, MONSTER, far);
    set_mp_ap(&mut fight, MONSTER, 5, 1);
    assert!(!fight.move_to_cast(&g, reach_table().level(30, 1).unwrap(), MONSTER, ally, 1, &mut out));
    assert_eq!(fight.cell_of(MONSTER), far);
    assert!(out.is_empty());
}

#[test]
fn with_one_mp_a_monster_takes_one_step_towards_its_ally() {
    let (g, mut fight) = started();
    let ally = MONSTER - 1;
    let goal = fight.cell_of(ally);
    let far = free_cell_at(&g, &fight, goal, 5);
    set_cell(&mut fight, MONSTER, far);
    set_mp_ap(&mut fight, MONSTER, 1, 6);
    let mut out = Vec::new();
    assert!(fight.move_to_cast(&g, reach_table().level(30, 1).unwrap(), MONSTER, ally, 1, &mut out));
    assert_eq!(g.distance(fight.cell_of(MONSTER), goal), 4);
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().mp, 0);
}

#[test]
fn the_influence_of_a_buff_follows_the_game_table_and_the_middle_jet() {
    // spec 44 §38: 96 gives 100 times the middle of its jet, taken away for the caster's own team
    let dice = |text: &str| spells::Effect { dice: spells::Dice::parse(text), ..spells::Effect::new(96, 1, 1) };
    assert_eq!(middle_jet(&dice("2d6+1")), 7, "(1 + 6) / 2 * 2 + 1");
    assert_eq!(middle_jet(&dice("0d0+1")), 1);
    assert_eq!(middle_jet(&spells::Effect::new(96, 1, 1)), 0, "no jet reads as 0");
    assert_eq!(buff_influence(&[dice("0d0+1")], false), 100);
    assert_eq!(buff_influence(&[dice("0d0+1")], true), -100);
    let fixed = spells::Effect::new(265, 1, 1);
    assert_eq!(buff_influence(&[fixed], false), -1000, "265 falls through to 765");
    assert_eq!(buff_influence(&[spells::Effect::new(132, 1, 1)], false), 2000);
}

#[test]
fn get_influence_follows_the_game_damage_table_by_jet() {
    // spec 44 §48: 91 to 100 give 500 times the middle, 101 gives 1000 times the maximum, 168 gives 1500 times the
    // maximum, 950 is fixed at 2500, anything else is the middle of its jet
    let jet = |id: u32, text: &str| spells::Effect { dice: spells::Dice::parse(text), ..spells::Effect::new(id, 1, 1) };
    assert_eq!(max_jet(&jet(101, "2d6+1")), 13, "2 * 6 + 1");
    assert_eq!(middle_jet(&jet(101, "2d6+1")), 7);
    assert_eq!(get_influence(&[jet(95, "2d6+1")]), 500 * 7, "91 to 100: 500 times the middle");
    assert_eq!(get_influence(&[jet(101, "2d6+1")]), 1000 * 13, "101: 1000 times the maximum");
    assert_eq!(get_influence(&[jet(168, "2d6+1")]), 1500 * 13, "168: 1500 times the maximum");
    assert_eq!(get_influence(&[spells::Effect::new(950, 1, 1)]), 2500, "950 is fixed");
    assert_eq!(get_influence(&[jet(132, "2d6+1")]), 7, "any other id: the middle of the jet");
    assert_eq!(get_influence(&[spells::Effect::new(132, 1, 1)]), 0, "no jet reads as 0");
    assert_eq!(get_influence(&[jet(101, "2d6+1"), jet(132, "2d6+1")]), 1000 * 13 + 7, "the effects add up");
}

#[test]
fn the_ia102_buffs_its_ally_with_the_best_influence_not_the_first_buff() {
    // spec 44 §38: 40 (effect 132, -2000 to an ally) comes first, 41 (effect 96 with jet 0d0+1, -100) is the best
    let table = SpellTable::parse("40:1:2:1:2:0:132,1,1,0,100,0d0+0\n41:1:2:1:2:0:96,1,1,0,100,0d0+1\n")
        .unwrap()
        .with_types("40:1\n41:1\n")
        .unwrap();
    let (_, mut fight) = started();
    let ally = FIRST_MONSTER_ID - 1;
    set_cell(&mut fight, ally, cells().into_iter().find(|&c| c != 200).unwrap());
    let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    f.ia = IA_102;
    f.spells = vec![(40, 1), (41, 1)];
    f.ap = 6;
    assert_eq!(fight.ia102_buff(&table, MONSTER, ally), Some((41, 1)));
}

#[test]
fn the_ia102_does_not_fall_back_to_a_cheaper_buff_when_the_best_one_does_not_fit() {
    // spec 44 §65: 40 (effect 96, -100 to an ally of its team) is the best but costs 6 AP; 41 (effect 132) costs 2
    // and would fit. The game chooses 40 and then casts nothing this step.
    let table = SpellTable::parse("40:1:6:1:2:0:96,1,1,0,100,0d0+1\n41:1:2:1:2:0:132,1,1,0,100,0d0+0\n")
        .unwrap()
        .with_types("40:1\n41:1\n")
        .unwrap();
    let (g, mut fight) = started();
    let ally = MONSTER - 1;
    let beside = next_to(&g, fight.cell_of(MONSTER));
    set_cell(&mut fight, ally, beside);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = IA_102;
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells = vec![(40, 1), (41, 1)];
    set_mp_ap(&mut fight, MONSTER, 3, 3);
    assert_eq!(fight.ia102_buff(&table, MONSTER, ally), Some((40, 1)));
    fight.pass(1, &g, &table);
    let a = fight.fighters.iter().find(|f| f.id == ally).unwrap();
    assert!(a.buffs.is_empty(), "the IA 102 monster cast the cheaper buff instead of waiting");
}

#[test]
fn the_ia102_chooses_the_best_buff_even_when_the_ally_already_carries_it() {
    // spec 44 §65: the game does not check a buff the ally carries, so the choice is the same
    let table = SpellTable::parse("40:1:2:1:2:0:96,1,1,0,100,0d0+1\n41:1:2:1:2:0:132,1,1,0,100,0d0+0\n")
        .unwrap()
        .with_types("40:1\n41:1\n")
        .unwrap();
    let (_, mut fight) = started();
    let ally = MONSTER - 1;
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells = vec![(40, 1), (41, 1)];
    fight.add_buff(ally, MONSTER, 96, 1, 5, 40);
    assert_eq!(fight.ia102_buff(&table, MONSTER, ally), Some((40, 1)));
}

#[test]
fn the_ia102_takes_its_buff_and_its_heal_by_type() {
    // spec 44 §34: the ally buff is a spell of type 1 and the heal one of type 3, whatever their effects
    let (g, mut fight) = started();
    make_ia102(&mut fight);
    let friend = FIRST_MONSTER_ID - 1;
    let beside = next_to(&g, fight.cell_of(MONSTER));
    set_cell(&mut fight, friend, beside);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ap = 6;
    let by = |types: &str| {
        SpellTable::parse("40:1:2:1:2:0:118,5,5,3,100,0d0+0\n41:1:2:1:2:0:108,10,10,0,100,0d0+0\n")
            .unwrap()
            .with_types(types)
            .unwrap()
    };
    assert!(fight.ia102_buff(&by("40:2\n41:3\n"), MONSTER, friend).is_none(), "a type 2 spell is no ally buff");
    assert_eq!(fight.ia102_buff(&by("40:1\n41:3\n"), MONSTER, friend), Some((40, 1)));
    let me = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    let cell = fight.cell_of(friend);
    assert_eq!(fight.best_heal(&g, &by("40:1\n41:3\n"), me, cell), Some((41, 1)));
    assert_eq!(fight.best_heal(&g, &by("40:1\n41:4\n"), me, cell), None, "a teleport of type 4 is no heal");
}

#[test]
fn a_ia102_buffs_its_hurt_ally_and_then_heals_it_in_the_same_turn() {
    let (g, mut fight) = started();
    make_ia102(&mut fight);
    let ally = MONSTER - 1;
    let near = next_to(&g, fight.cell_of(ally));
    set_cell(&mut fight, MONSTER, near);
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    set_life(&mut fight, ally, 20);
    fight.pass(1, &g, &ia102_table());
    let a = fight.fighters.iter().find(|f| f.id == ally).unwrap();
    assert!(a.buffs.iter().any(|b| b.spell == 40), "the ally got no buff");
    assert!(a.life > 20, "the hurt ally was not healed");
    assert!(a.life <= a.max_life, "the heal went over the maximum life");
}

#[test]
fn a_ia102_without_a_friend_walks_away_from_its_foes() {
    let (g, mut fight) = started();
    make_ia102(&mut fight);
    set_life(&mut fight, MONSTER - 1, 0);
    let hero_cell = fight.cell_of(1);
    let near = next_to(&g, hero_cell);
    set_cell(&mut fight, MONSTER, near);
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    // agility 100 against the character's 0: the tackle chance is 150 and never draws (spec 47 §21), so this test
    // is about the walk and not about the tackle of the IA 102 monster's first step
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().stats =
        FightStats::default().with(crate::items::effect::AGILITY, 100);
    fight.pass(1, &g, &ia102_table());
    let after = fight.cell_of(MONSTER);
    assert!(after != near, "the IA 102 monster stayed next to the character");
    assert!(g.distance(after, hero_cell) > g.distance(near, hero_cell));
}

/// The IA 102 monster's buff that needs sight (spec 44 R10, 2): with a fighter between the IA 102 monster and its ally, and no MP to
/// walk, it casts nothing; with the sight clear, it casts the buff on the ally.
#[test]
fn the_ia102_buff_that_needs_sight_is_not_cast_through_a_fighter() {
    let table = SpellTable::parse("40:1:2:1:3:1:118,5,5,3,100,0d0+0\n").unwrap().with_types("40:1\n").unwrap();
    for blocked in [true, false] {
        let (g, mut fight) = open_sight();
        make_ia102(&mut fight);
        let ally = MONSTER - 1;
        let ia102 = fight.cell_of(MONSTER);
        let middle = along(&g, ia102, 1, 1);
        set_cell(&mut fight, ally, along(&g, ia102, 1, 2));
        set_cell(&mut fight, 1, if blocked { middle } else { along(&g, ia102, 5, 3) });
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells = vec![(40, 1)];
        let mut out = Vec::new();
        fight.ia102_turn(&g, &table, MONSTER, 1, &mut out);
        let a = fight.fighters.iter().find(|f| f.id == ally).unwrap();
        assert_eq!(a.buffs.is_empty(), blocked, "sight through a fighter: blocked is {blocked}");
    }
}

/// A hidden fighter (the invisibility buff, effect 150) is no candidate of the monsters' searches for the nearest foe or
/// ally, of the lowest-life foes, nor of IA 1's list (spec 44 R10, 3). The IA 102 monster's own ally search keeps it, as
/// the game's does.
#[test]
fn a_hidden_fighter_is_no_candidate_of_the_ai_searches_but_the_ia102_friend_search_keeps_it() {
    let hidden = |id: i64, fight: &mut Fight| {
        let buff = Buff {
            effect: INVISIBILITY_EFFECT,
            value: 0,
            turns: 2,
            caster: id,
            spell: 0,
            spell_level: 0,
            debuffable: true,
            over_time: None,
            on_hit: None,
            state: None,
        };
        fight.fighters.iter_mut().find(|f| f.id == id).unwrap().buffs.push(buff);
    };
    let (g, mut fight) = started();
    let ally = MONSTER - 1;
    assert_eq!(fight.nearest_friend(&g, MONSTER), Some(ally));
    assert_eq!(fight.nearest_foe(&g, MONSTER), Some(1));
    assert!(fight.ia1_ranked(&g, MONSTER, true).contains(&ally));
    hidden(ally, &mut fight);
    hidden(1, &mut fight);
    assert_eq!(fight.nearest_friend(&g, MONSTER), None, "the hidden ally is not the nearest friend");
    assert_eq!(fight.nearest_foe(&g, MONSTER), None, "the hidden character is no foe to walk to");
    assert!(fight.foes_low_life_first(MONSTER).is_empty());
    assert!(!fight.ia1_ranked(&g, MONSTER, true).contains(&ally));
    assert!(!fight.ia1_ranked(&g, MONSTER, false).contains(&1));
    assert_eq!(
        fight.nearest_friend_no_summon(&g, MONSTER),
        Some(ally),
        "the IA 102 monster's search does not look at hidden"
    );
}

/// The IA 102 monster takes the first of two buffs of equal influence in the game's walk of the spell map, which goes by
/// the spell id: 40 before 42, whatever the order of the monster's list (spec 44 R10, 5a).
#[test]
fn the_ia102_takes_the_first_of_equal_buffs_in_the_game_order_of_the_spell_ids() {
    let table = SpellTable::parse("40:1:2:1:2:0:118,5,5,3,100,0d0+0\n42:1:2:1:2:0:118,5,5,3,100,0d0+0\n")
        .unwrap()
        .with_types("40:1\n42:1\n")
        .unwrap();
    let (_, mut fight) = started();
    let ally = FIRST_MONSTER_ID - 1;
    set_cell(&mut fight, ally, cells().into_iter().find(|&c| c != 200).unwrap());
    let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    f.ia = IA_102;
    f.spells = vec![(42, 1), (40, 1)];
    f.ap = 6;
    assert_eq!(fight.ia102_buff(&table, MONSTER, ally), Some((40, 1)));
}

/// On a tie the nearest ally is the first one of the game's walk, which lists the monsters' team and orders each
/// team by the id hash: of -2001 and -2002 at the same distance, -2001 (spec 44 R10, 5b). The list order of our
/// fight does not change it.
#[test]
fn the_nearest_ally_on_a_tie_is_the_first_one_of_the_game_walk() {
    let (g, mut fight) = started();
    let mut third = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().clone();
    third.id = FIRST_MONSTER_ID - 2;
    fight.fighters.push(third);
    let ia102 = fight.cell_of(MONSTER);
    let free: Vec<i32> = (0..8u8)
        .map(|d| g.neighbor(ia102, d, true))
        .filter(|&c| c >= 0 && fight.fighters.iter().all(|f| f.cell != c))
        .take(2)
        .collect();
    assert_eq!(free.len(), 2, "two free cells next to the IA 102 monster");
    set_cell(&mut fight, FIRST_MONSTER_ID - 1, free[0]);
    set_cell(&mut fight, FIRST_MONSTER_ID - 2, free[1]);
    assert_eq!(fight.nearest_friend_no_summon(&g, MONSTER), Some(FIRST_MONSTER_ID - 1));
    assert_eq!(fight.nearest_friend(&g, MONSTER), Some(FIRST_MONSTER_ID - 1));
    let last = fight.fighters.len() - 1;
    let other = fight.fighters.iter().position(|f| f.id == FIRST_MONSTER_ID - 1).unwrap();
    fight.fighters.swap(other, last);
    assert_eq!(fight.nearest_friend(&g, MONSTER), Some(FIRST_MONSTER_ID - 1), "the list order is not the game's");
}

#[test]
fn a_monster_skips_a_spell_on_its_wait_and_takes_the_next_one() {
    let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:0:0:2:0\n");
    let hero_cell = fight.cell_of(1);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(7));
    fight.record_monster_cast(MONSTER, 7, hero_cell, 2);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8));
}

#[test]
fn a_monster_respects_the_limit_per_turn_and_per_target() {
    let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:1:0:0:0\n8:1:-:-:0:0:0:1:0:0\n");
    let hero_cell = fight.cell_of(1);
    fight.record_monster_cast(MONSTER, 7, hero_cell, 0);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "one per turn");
    let (g, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:0:1:0:0\n");
    let other = g.neighbor(hero_cell, 1, true);
    fight.record_monster_cast(MONSTER, 7, hero_cell, 0);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "one per target");
    assert_eq!(first_launchable(&fight, &table, other), Some(7), "another cell is fine");
}

#[test]
fn a_monster_wait_of_one_blocks_its_turn_and_frees_it_at_the_next() {
    // spec 44 §84: the wait of one blocks the rest of the caster's turn, and the turn's end forgets it
    let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:0:0:1:0\n");
    let hero_cell = fight.cell_of(1);
    fight.record_monster_cast(MONSTER, 7, hero_cell, 1);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "the wait of one blocks spell 7 this turn");
    fight.end_turn_buffs(MONSTER);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(7), "free at the next turn");
}

#[test]
fn a_monster_wait_of_two_blocks_the_next_turn_too_and_frees_it_after_it() {
    // spec 44 §84: the wait of two blocks the caster's next turn and goes at the end of that turn
    let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:0:0:2:0\n");
    let hero_cell = fight.cell_of(1);
    fight.record_monster_cast(MONSTER, 7, hero_cell, 2);
    fight.end_turn_buffs(MONSTER);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "still waiting at the next turn");
    fight.end_turn_buffs(MONSTER);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(7), "free after that turn");
}

#[test]
fn a_monster_per_turn_limit_counts_the_casts_that_still_wait_across_turns() {
    // spec 44 §84: a cast with a wait of two still counts against the limit of one per turn in the next turn
    let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:1:0:2:0\n");
    let hero_cell = fight.cell_of(1);
    fight.record_monster_cast(MONSTER, 7, hero_cell, 2);
    fight.end_turn_buffs(MONSTER);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "one per turn, still counted");
    fight.end_turn_buffs(MONSTER);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(7), "the cast is forgotten after its wait");
}

#[test]
fn a_monster_cast_with_no_wait_counts_for_the_rest_of_its_turn_only() {
    // spec 44 §84: a wait of zero counts against the limit per turn until the end of the caster's turn
    let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:1:0:0:0\n");
    let hero_cell = fight.cell_of(1);
    fight.record_monster_cast(MONSTER, 7, hero_cell, 0);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "counted for the rest of the turn");
    fight.end_turn_buffs(MONSTER);
    assert_eq!(first_launchable(&fight, &table, hero_cell), Some(7), "forgotten at the end of the turn");
}

#[test]
fn a_monster_reaches_with_its_range_stat_when_the_level_allows_it() {
    let (g, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:0:0:0:1\n");
    let hero_cell = fight.cell_of(1);
    let from = cells().into_iter().find(|&c| g.distance(c, hero_cell) == 2).unwrap();
    set_cell(&mut fight, MONSTER, from);
    let l = table.level(7, 1).unwrap();
    let reach = |fight: &Fight| fight.reach_ok(&g, MONSTER, from, hero_cell, l);
    assert!(!reach(&fight), "the level's range of 1 does not reach two cells");
    fight.add_buff(MONSTER, MONSTER, 117, 2, 2, 900);
    assert!(reach(&fight), "the range stat of 2 adds to the maximum");
}

#[test]
fn a_monster_cast_is_recorded_against_the_fighter_on_the_cell() {
    let (_, mut fight, _) = monster_with_two_spells("");
    let hero_cell = fight.cell_of(1);
    fight.record_monster_cast(MONSTER, 7, hero_cell, 3);
    assert_eq!(fight.launches(MONSTER, 7), vec![Launch { spell: 7, target: Some(1), cooldown: 3 }]);
}

#[test]
fn a_spell_costs_ap_hits_a_monster_and_a_fight_without_monsters_is_won() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 10);
    set_life(&mut fight, MONSTER - 1, 0);
    let out = fight.cast(1, &g, 7, c1, &SpellTable::default(), &[]);
    assert!(out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 })));
    assert!(out.contains(&game(Some(1), FightAction::Ap { target: 1, delta: -3 })));
    assert_eq!(fight.fighters[0].ap, 6 - SPELL_AP);
    assert_eq!(fight.outcome(), Some(0));
    assert!(matches!(
        fight.end_for(1, &[Ending { hero: 1, gain: Gain::default(), who: who(), items: Vec::new() }]),
        ServerMessage::FightEnded { .. }
    ));
}

#[test]
fn a_monster_buff_that_fails_sends_302_and_is_not_recorded() {
    let (g, mut fight) = started();
    let table = buffing_monster(&mut fight, 1).with_criticals("9:1:0:1:0:0:-:-:-\n").unwrap();
    let out = fight.pass(1, &g, &table);
    let text = format!("{out:?}");
    assert!(text.contains("kind: 302"), "the buff fails (GA302): {text}");
    assert!(!text.contains("kind: 118"), "the buff effect is not applied");
    let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert!(monster.buffs.is_empty(), "no buff on the monster");
    assert!(fight.launches(MONSTER, 9).is_empty(), "no launch record");
}

#[test]
fn ia_1_repeats_a_zero_ap_buff_until_the_loop_guard_stops_it() {
    // Ours: the game repeats a cast without spending a count, so a spell that costs no AP and has no other
    // limit repeats; only the loop guard IA1_STEP_CAP ends the turn (spec 44 §29, choice c).
    let (g, mut fight) = started();
    buffing_monster(&mut fight, 1);
    let table = SpellTable::parse("9:1:0:0:0:0:118,5,5,3,100,0d0+0\n").unwrap().with_types("9:1\n").unwrap();
    let out = fight.pass(1, &g, &table);
    let casts = format!("{out:?}").matches("kind: 300").count();
    // the first step is the idle phase 0 (spec 44 §27), so the cast comes on step 2 and each later step repeats it
    assert_eq!(casts, super::IA1_STEP_CAP as usize - 1, "one cast per step after the idle one, up to the guard");
}

#[test]
fn ia_1_buffs_itself_before_it_acts_and_repeats_the_buff_while_the_ap_pays() {
    let (g, mut fight) = started();
    let table = buffing_monster(&mut fight, 1);
    let out = fight.pass(1, &g, &table);
    let text = format!("{out:?}");
    assert!(text.contains("kind: 300, fields: [\"-2000\""), "the monster casts its buff (GA300): {text}");
    assert!(text.contains("kind: 118"), "the buff effect is applied");
    assert!(text.contains("\"-2000,-2\""), "2 AP paid");
    // the game does not filter a buff the fighter carries (spec 44 §29, choice e, removed): the buff is cast
    // again while the AP pays, 6 AP at 2 each
    let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert_eq!(monster.buffs.iter().filter(|b| b.spell == 9).count(), 3);
    assert_eq!(monster.ap, 0);
}

#[test]
fn ia_1_buffs_an_ally_in_range_when_it_has_no_buff_on_itself() {
    let (g, mut fight) = started();
    let table = SpellTable::parse("9:1:2:0:0:0:118,5,5,3,100,0d0+0\n10:1:2:1:3:0:118,5,5,3,100,0d0+0\n")
        .unwrap()
        .with_types("9:1\n10:1\n")
        .unwrap();
    let near = next_to(&g, fight.cell_of(MONSTER));
    set_cell(&mut fight, FIRST_MONSTER_ID - 1, near);
    let buyer = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    buyer.ia = 1;
    buyer.spells = vec![(10, 1)];
    let out = fight.pass(1, &g, &table);
    assert!(format!("{out:?}").contains("kind: 300"), "the buyer casts");
    let ally = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap();
    // no filter for a buff already carried (spec 44 §29, choice e, removed): the buyer repeats it while its AP pays
    assert_eq!(ally.buffs.iter().filter(|b| b.spell == 10).count(), 3, "the ally got the buff 3 times: 6 AP at 2 each");
    let buyer = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert!(buyer.buffs.iter().all(|b| b.spell != 10), "not on itself");
}

#[test]
fn ia_1_repeats_its_attack_on_the_same_cell_while_the_ap_pays() {
    let (g, mut fight) = started();
    let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
    let hero_cell = fight.cell_of(1);
    set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
    let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    monster.ia = 1;
    monster.spells = vec![(11, 1)];
    fight.pass(1, &g, &table);
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().ap, 0, "three casts of 2 AP from 6");
    assert_eq!(life_of(&fight, 1), 50 - 3 * 4, "each cast hits for 4 (the character had 50)");
}

#[test]
fn ia_1_hits_an_adjacent_enemy_without_walking() {
    let (g, mut fight) = started();
    let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
    let hero_cell = fight.cell_of(1);
    let near = next_to(&g, hero_cell);
    set_cell(&mut fight, MONSTER, near);
    let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    monster.ia = 1;
    monster.spells = vec![(11, 1)];
    let out = fight.pass(1, &g, &table);
    let text = format!("{out:?}");
    assert!(text.contains("kind: 300"), "the monster casts on the hero from where it stands");
    assert!(!text.contains("Movement { action: 1, actor: -2000"), "no walk before the cast");
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().ap, 0, "the repeats spend the 6 AP");
}

#[test]
fn ia_1_goes_for_the_nearest_enemy_not_for_the_character() {
    let (g, mut fight) = started();
    let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
    // the second monster is out of the fight, so only the character and our summon can be hit
    fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().life = 0;
    let summon_cell = next_to(&g, fight.cell_of(MONSTER));
    let sheet = Sheet {
        look: Look::default(),
        level: 1,
        life: 30,
        ap: 6,
        mp: 3,
        initiative: 1,
        resistances: [0; 7],
        characteristics: None,
        numbers: None,
        spells: Vec::new(),
        reward: Default::default(),
        drops: Vec::new(),
        ia: 0,
    };
    let summon = fight.summon(1, &sheet, summon_cell).expect("a summon");
    let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    monster.ia = 1;
    monster.spells = vec![(11, 1)];
    let hero_life = fight.fighters.iter().find(|f| f.id == 1).unwrap().life;
    fight.pass(1, &g, &table);
    assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().life, hero_life, "the character is not hit");
    assert!(fight.fighters.iter().find(|f| f.id == summon).unwrap().life < 30, "the nearest enemy is hit");
}

#[test]
fn ia_1_buffs_itself_first_and_repeats_the_buff_while_the_ap_pays() {
    let (g, mut fight) = started();
    let table = ia_1_table();
    let hero_cell = fight.cell_of(1);
    set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
    // the other monster is out of the fight: a buff would send the monster walking to it (the low list, spec 44 §29)
    fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().life = 0;
    ia_1_monster(&mut fight, vec![(9, 1), (11, 1)]);
    let out = fight.pass(1, &g, &table);
    let text = format!("{out:?}");
    assert!(text.contains("fields: [\"-2000\", \"9,"), "the buff is cast");
    assert!(!text.contains("fields: [\"-2000\", \"11,"), "the buff repeats while the AP pays: no attack");
    let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert_eq!(monster.buffs.iter().filter(|b| b.spell == 9).count(), 3, "6 AP at 2 each");
    assert_eq!(monster.ap, 0);
    assert_eq!(life_of(&fight, 1), 50, "no attack reached");
}

#[test]
fn ia_1_puts_the_fighter_in_path_order_with_itself_first() {
    let (g, mut fight) = started();
    let hero_cell = fight.cell_of(1);
    let ally = FIRST_MONSTER_ID - 1;
    // the monster two cells from the character: its path to the character is 2, to the ally beside it 1
    let monster_cell = cells().into_iter().find(|&c| g.distance(c, hero_cell) == 2).unwrap();
    set_cell(&mut fight, MONSTER, monster_cell);
    let beside =
        cells().into_iter().find(|&c| (g.distance(c, monster_cell) == 1) && g.distance(c, hero_cell) >= 2).unwrap();
    set_cell(&mut fight, ally, beside);
    let order = fight.ia1_ranked(&g, MONSTER, false);
    assert_eq!(order[0], MONSTER, "the monster itself is at path 0");
    let at = |id| order.iter().position(|&x| x == id).unwrap();
    assert!(at(ally) < at(1), "the ally beside the monster (path 1) comes before the character (longer path)");
}

#[test]
fn ia_1_hits_a_friend_next_to_it_when_the_friend_flag_is_off() {
    let (g, mut fight) = started();
    let table = ia_1_table();
    let ally = FIRST_MONSTER_ID - 1;
    let monster_cell = cells().into_iter().find(|&c| g.distance(c, fight.cell_of(1)) >= 4).unwrap();
    set_cell(&mut fight, MONSTER, monster_cell);
    let beside = next_to(&g, monster_cell);
    set_cell(&mut fight, ally, beside);
    let before = life_of(&fight, ally);
    ia_1_monster(&mut fight, vec![(11, 1)]);
    fight.pass(1, &g, &table);
    assert!(life_of(&fight, ally) < before, "the friend next to it is the first in reach and it hits it");
}

#[test]
fn ia_1_friend_flag_skips_allies_in_its_attack_list() {
    let (g, mut fight) = started();
    let table = ia_1_table();
    let ally = FIRST_MONSTER_ID - 1;
    let neighbours = |c: i32| -> Vec<i32> {
        (0..8u8).map(|d| g.neighbor(c, d, true)).filter(|&n| n >= 0 && g.distance(n, c) == 1).collect()
    };
    // a cell far from the character with two neighbours of its own: the ally on one, the character on the other
    let monster_cell =
        cells().into_iter().find(|&c| g.distance(c, fight.cell_of(1)) >= 4 && neighbours(c).len() >= 2).unwrap();
    set_cell(&mut fight, MONSTER, monster_cell);
    let free = neighbours(monster_cell);
    set_cell(&mut fight, ally, free[0]);
    set_cell(&mut fight, 1, free[1]);
    ia_1_monster(&mut fight, vec![(11, 1)]);
    let goals = |items: Vec<Ia1Item>| -> Vec<i64> {
        items
            .into_iter()
            .map(|item| match item {
                Ia1Item::Cast { goal, .. } => goal,
                Ia1Item::Walk { goal, .. } => goal,
                Ia1Item::TeleportCast { goal, .. } | Ia1Item::CastAt { goal, .. } => goal,
            })
            .collect()
    };
    let open = goals(fight.ia1_attack_items(&g, &table, MONSTER, false));
    assert!(open.contains(&ally) && open.contains(&1), "with the flag off the ally and the character are in the list");
    let closed = goals(fight.ia1_attack_items(&g, &table, MONSTER, true));
    assert_eq!(closed, vec![1], "with the flag on only the enemy stays in the list");
}

#[test]
fn ia_1_with_no_attack_in_reach_walks_on_its_last_step_and_does_not_cast_after() {
    let (g, mut fight) = started();
    let table = ia_1_table();
    let hero_cell = fight.cell_of(1);
    let far = cells()
        .into_iter()
        .find(|&c| g.distance(c, hero_cell) == 4 && fight.fighters.iter().all(|f| f.cell != c))
        .unwrap();
    set_cell(&mut fight, MONSTER, far);
    ia_1_monster(&mut fight, vec![(11, 1)]);
    let out = fight.pass(1, &g, &table);
    assert!(!format!("{out:?}").contains("kind: 300"), "no cast: the attack phase came before the walk");
    let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert!(g.distance(monster.cell, hero_cell) < 4, "it walked towards the nearest foe");
    assert_eq!(monster.ap, 6, "no AP spent");
}

#[test]
fn ia_1_with_nothing_to_cast_walks_on_the_fourth_step_of_its_turn() {
    let (g, mut fight) = started();
    let table = ia_1_table();
    let hero_cell = fight.cell_of(1);
    let far = cells()
        .into_iter()
        .find(|&c| g.distance(c, hero_cell) == 4 && fight.fighters.iter().all(|f| f.cell != c))
        .unwrap();
    set_cell(&mut fight, MONSTER, far);
    ia_1_monster(&mut fight, Vec::new());
    fight.pass(1, &g, &table);
    let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert!(monster.mp < 3, "the walk of the fourth step spent MP");
}

#[test]
fn ia_2_and_ia_3_heal_a_hurt_ally_in_phase_4() {
    // spec 44 §35 (phase 4, the game's HealFighterMind): the ally next to the monster is healed by 10
    let table = SpellTable::parse("12:1:2:1:3:0:108,10,10,0,100,0d0+0\n").unwrap().with_types("12:3\n").unwrap();
    let run = |ia: u8| {
        let (g, mut fight) = started();
        let ally = FIRST_MONSTER_ID - 1;
        let near = next_to(&g, fight.cell_of(MONSTER));
        set_cell(&mut fight, ally, near);
        set_life(&mut fight, ally, 20);
        ia_2_monster(&mut fight, vec![(12, 1)], 6, 3);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = ia;
        fight.pass(1, &g, &table);
        fight.fighters.iter().find(|f| f.id == ally).unwrap().life
    };
    assert_eq!(run(2), 50, "IA 2 heals the hurt ally in phase 4 each time the AP pays: 6 AP, 3 heals (spec 44 §35)");
    assert_eq!(run(3), 50, "IA 3 heals too (spec 44 §35)");
    assert_eq!(run(1), 20, "IA 1 does not heal");
}

#[test]
fn a_monster_heals_itself_and_never_goes_above_its_maximum() {
    // spec 44 §35: the monster is its own candidate (path 0); a heal stops at the maximum life
    let (g, mut fight) = started();
    let table = healing_monster(&mut fight);
    set_life(&mut fight, MONSTER, 55);
    ia_2_monster(&mut fight, vec![(9, 1)], 6, 3);
    fight.pass(1, &g, &table);
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().life, 60, "capped at max_life");
}

#[test]
fn a_full_life_monster_is_no_candidate_and_the_hurt_ally_gets_the_heal() {
    // spec 44 §35: only the fighters below their maximum are candidates
    let (g, mut fight) = started();
    let table = healing_monster(&mut fight);
    let ally = FIRST_MONSTER_ID - 1;
    let near = next_to(&g, fight.cell_of(MONSTER));
    set_cell(&mut fight, ally, near);
    for f in fight.fighters.iter_mut().filter(|f| f.team == 1 && f.id != MONSTER) {
        f.max_life = 60;
    }
    set_life(&mut fight, ally, 20);
    ia_2_monster(&mut fight, vec![(9, 1)], 6, 3);
    fight.pass(1, &g, &table);
    assert_eq!(fight.fighters.iter().find(|f| f.id == ally).unwrap().life, 50, "3 heals of 10 with 6 AP");
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().life, 60);
}

#[test]
fn ia_2_and_ia_3_attack_a_foe_in_reach_before_they_heal_an_ally() {
    for ia in [2u8, 3] {
        // Spell 7 hits for 4 from 2 to 3 cells; spell 12 heals for 10 from 1 to 3 cells. Each costs 3 AP and the monster
        // has 3: only one of them can be cast this turn.
        let table = SpellTable::parse("7:1:3:2:3:0:100,4,4\n12:1:3:1:3:0:108,10,10\n")
            .unwrap()
            .with_types("7:0\n12:3\n")
            .unwrap();
        let (g, mut fight) = started();
        let stand = cells().into_iter().find(|&c| g.distance(200, c) == 2).unwrap();
        set_cell(&mut fight, MONSTER, stand);
        // The other monster is the hurt ally: out of the character's reach and without MP, so it does nothing.
        let ally = FIRST_MONSTER_ID - 1;
        let beside = cells().into_iter().find(|&c| g.distance(stand, c) == 1 && g.distance(200, c) >= 2).unwrap();
        set_cell(&mut fight, ally, beside);
        set_life(&mut fight, ally, 20);
        fight.fighters.iter_mut().find(|f| f.id == ally).unwrap().mp = 0;
        let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        monster.ia = ia;
        monster.spells = vec![(7, 1), (12, 1)];
        monster.max_ap = 3;
        fight.pass(1, &g, &table);
        assert_eq!(life_of(&fight, 1), 46, "the attack in reach is cast first, and only it hits");
        assert_eq!(life_of(&fight, ally), 20, "the heal waits: the monster has AP for one spell");
        if ia == 3 {
            // IA 3 phase 6 (spec 44 §33): with MP left after the cast, it walks away from the nearest foe
            assert!(g.distance(fight.cell_of(MONSTER), 200) > 2, "IA 3 walks away with the MP it has left");
        } else {
            // IA 2 phase 6 (spec 44 §32): with MP left after the cast, it walks next to the nearest foe
            assert_eq!(g.distance(fight.cell_of(MONSTER), 200), 1, "IA 2 walks to the hero with the MP it has left");
        }
    }
}

#[test]
fn ia_2_repeats_its_attack_on_the_same_cell_while_the_ap_pays() {
    let (g, mut fight) = started();
    // a type 0 attack of 2 AP, 4 damage, range 1: three casts pay 6 AP, and the repeats spend no step
    let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
    let hero_cell = fight.cell_of(1);
    set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
    ia_2_monster(&mut fight, vec![(11, 1)], 6, 0);
    let hero_before = life_of(&fight, 1);
    fight.pass(1, &g, &table);
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().ap, 0, "the repeats spend the 6 AP");
    assert_eq!(hero_before - life_of(&fight, 1), 12, "three hits of 4 on the hero");
}

#[test]
fn ia_2_walks_to_the_nearest_foe_when_it_has_no_spell() {
    // phase 6 (spec 44 §32): with no spell, it walks until it stands next to the nearest foe
    let (g, mut fight) = started();
    let table = SpellTable::parse("").unwrap();
    let far = cells().into_iter().find(|&c| g.distance(200, c) == 4).unwrap();
    set_cell(&mut fight, MONSTER, far);
    ia_2_monster(&mut fight, Vec::new(), 6, 3);
    fight.pass(1, &g, &table);
    assert_eq!(g.distance(fight.cell_of(MONSTER), 200), 1, "it walked three cells and stands next to the hero");
}

#[test]
fn ia_2_walks_into_reach_and_casts_as_a_low_priority_attack() {
    // phase 5 (spec 44 §8 and §32): no attack reaches from where it stands, so it walks to a cell that reaches and casts
    let (g, mut fight) = started();
    let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
    let far = cells().into_iter().find(|&c| g.distance(200, c) == 3).unwrap();
    set_cell(&mut fight, MONSTER, far);
    ia_2_monster(&mut fight, vec![(11, 1)], 6, 3);
    let hero_before = life_of(&fight, 1);
    fight.pass(1, &g, &table);
    assert!(hero_before > life_of(&fight, 1), "the walk ends next to the hero and the cast hits");
    assert_eq!(g.distance(fight.cell_of(MONSTER), 200), 1, "it casts from a cell in reach");
}

#[test]
fn ia_2_buffs_itself_in_phase_2_and_the_buff_spends_the_ap_before_the_attack() {
    let (g, mut fight) = started();
    // a self buff of range 0 (type 1, 2 AP) and an attack of 2 AP (type 0): the buff comes first, and its 2 AP are all
    let table = SpellTable::parse(
        "20:1:2:0:0:0:118,5,5,3,100,0d0+0\n\
         11:1:2:1:1:0:100,4,4,0,100,0d0+0\n",
    )
    .unwrap()
    .with_types("20:1\n11:0\n")
    .unwrap();
    let hero_cell = fight.cell_of(1);
    set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
    ia_2_monster(&mut fight, vec![(20, 1), (11, 1)], 2, 0);
    let hero_before = life_of(&fight, 1);
    fight.pass(1, &g, &table);
    let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert!(monster.buffs.iter().any(|b| b.spell == 20), "the self buff is on it");
    assert_eq!(life_of(&fight, 1), hero_before, "the 2 AP went to the buff: no attack this turn");
}

#[test]
fn ia_3_walks_away_in_phase_6_and_ia_2_walks_towards_the_foe() {
    // spec 44 §32 and §33: with nothing to cast, IA 2 walks to the nearest foe and IA 3 walks away from it
    let run = |ia: u8| {
        let (g, mut fight) = started();
        let table = SpellTable::parse("").unwrap();
        let near = cells().into_iter().find(|&c| g.distance(200, c) == 2).unwrap();
        set_cell(&mut fight, MONSTER, near);
        ia_2_monster(&mut fight, Vec::new(), 6, 3);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = ia;
        fight.pass(1, &g, &table);
        g.distance(fight.cell_of(MONSTER), 200)
    };
    assert_eq!(run(2), 1, "IA 2 walks next to the hero");
    assert!(run(3) > 2, "IA 3 walks away from the hero");
}

#[test]
fn ia_2_and_ia_3_set_a_trap_on_a_free_cell_around_the_foe_in_phase_6() {
    for ia in [2u8, 3] {
        let (g, mut fight) = started();
        let table = SpellTable::parse("30:1:2:0:8:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("30:5\n").unwrap();
        let near = cells().into_iter().find(|&c| g.distance(200, c) == 3).unwrap();
        set_cell(&mut fight, MONSTER, near);
        ia_2_monster(&mut fight, vec![(30, 1)], 6, 3);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = ia;
        let out = fight.pass(1, &g, &table);
        let me = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert_eq!(me.ap, 4, "IA {ia}: the trap spell cost its 2 AP, once");
        let cast = out.iter().find_map(|m| match m {
            ServerMessage::GameAction { kind: 300, fields, .. }
                if fields.get(1).is_some_and(|f| f.starts_with("30,")) =>
            {
                fields[1].split(',').nth(1).and_then(|c| c.parse::<i32>().ok())
            }
            _ => None,
        });
        let cell = cast.expect("the cast of the spell 30 is announced");
        assert_ne!(cell, 200, "IA {ia}: not on the foe");
        assert!(g.distance(cell, 200) <= 2, "IA {ia}: around the foe");
    }
}

#[test]
fn ia_2_casts_a_type_2_spell_on_the_foe_in_phase_6_before_any_trap() {
    let (g, mut fight) = started();
    let table = SpellTable::parse("31:1:2:0:8:0:100,4,4,0,100,0d0+0\n30:1:2:0:8:0:100,4,4,0,100,0d0+0\n")
        .unwrap()
        .with_types("31:2\n30:5\n")
        .unwrap();
    let near = cells().into_iter().find(|&c| g.distance(200, c) == 3).unwrap();
    set_cell(&mut fight, MONSTER, near);
    ia_2_monster(&mut fight, vec![(30, 1), (31, 1)], 6, 3);
    let state = fight.ia2_enemy_buff(&g, &table, MONSTER, 1, &mut Vec::new());
    assert_eq!(state, Some((0, 5)), "cast: phase 0, count 5");
    assert_eq!(fight.launches(MONSTER, 31).len(), 1);
    assert_eq!(fight.launches(MONSTER, 30).len(), 0, "the trap waits for the next step");
}

#[test]
fn an_unbewitch_enemy_buff_skips_a_foe_with_one_buff_or_with_more_than_two_of_the_monsters_team() {
    let (g, mut fight) = started();
    let table = SpellTable::parse("32:1:2:0:8:0:132,1,1,0,100,0d0+0\n").unwrap().with_types("32:2\n").unwrap();
    let near = cells().into_iter().find(|&c| g.distance(200, c) == 3).unwrap();
    set_cell(&mut fight, MONSTER, near);
    ia_2_monster(&mut fight, vec![(32, 1)], 6, 3);
    // one buff of the foe's own side: at most 1 enemy buff, skipped
    fight.add_buff(1, 1, 101, 1, 3, 5);
    assert_eq!(fight.ia2_enemy_buff(&g, &table, MONSTER, 1, &mut Vec::new()), None);
    // two: it goes
    fight.add_buff(1, 1, 101, 1, 3, 5);
    assert_eq!(fight.ia2_enemy_buff(&g, &table, MONSTER, 1, &mut Vec::new()), Some((0, 5)));
    // three buffs put by the monster's own team: skipped (more than 2)
    let (g, mut fight) = started();
    set_cell(&mut fight, MONSTER, near);
    ia_2_monster(&mut fight, vec![(32, 1)], 6, 3);
    for _ in 0..3 {
        fight.add_buff(1, MONSTER, 101, 1, 3, 5);
    }
    fight.add_buff(1, 1, 101, 1, 3, 5);
    fight.add_buff(1, 1, 101, 1, 3, 5);
    assert_eq!(fight.ia2_enemy_buff(&g, &table, MONSTER, 1, &mut Vec::new()), None);
}

#[test]
fn a_monster_with_no_trap_spell_does_not_try_one() {
    let (g, mut fight) = started();
    let table = SpellTable::parse("").unwrap();
    ia_2_monster(&mut fight, Vec::new(), 6, 3);
    assert!(!fight.ia2_trap(&g, &table, MONSTER, 1, &mut Vec::new()));
}

#[test]
fn ia_2_with_no_ap_and_no_mp_does_nothing() {
    let (g, mut fight) = started();
    let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
    let hero_cell = fight.cell_of(1);
    set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
    ia_2_monster(&mut fight, vec![(11, 1)], 0, 0);
    let hero_before = life_of(&fight, 1);
    let out = fight.pass(1, &g, &table);
    assert_eq!(life_of(&fight, 1), hero_before, "no cast without AP");
    assert!(!format!("{out:?}").contains("kind: 300"), "no spell cast message");
}

#[test]
fn a_monster_whose_ai_is_not_ported_keeps_the_current_behaviour() {
    let (g, mut fight) = started();
    let table = buffing_monster(&mut fight, 0);
    let out = fight.pass(1, &g, &table);
    assert!(!format!("{out:?}").contains("kind: 300"), "no buff cast");
    let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert!(monster.buffs.is_empty());
}

#[test]
fn the_character_dies_under_the_hits_and_the_monsters_win() {
    let (g, mut fight, table) = started_with_a_melee_spell();
    let c3 = g.neighbor(200, 3, true);
    set_cell(&mut fight, MONSTER, c3);
    set_life(&mut fight, 1, 4);
    let out = fight.pass(1, &g, &table);
    assert!(out.contains(&game(Some(1), FightAction::Life { source: MONSTER, target: 1, delta: -4 })));
    assert_eq!(fight.outcome(), Some(1));
    assert!(matches!(fight.states(), ServerMessage::FighterStates(v) if v.contains(&FighterTurnState::Dead(1))));
    assert!(
        !out.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id: 1, .. })),
        "no turn of the character after the end"
    );
}

#[test]
fn a_monster_with_a_damage_spell_walks_into_its_range_and_casts_it() {
    let g = grid();
    let table = SpellTable::parse("7:1:3:2:3:0:100,4,4\n").unwrap().with_types("7:0\n").unwrap();
    let mut members = members();
    members[0].2.spells = vec![(7, 1)];
    // ranged casts walk into reach only in IA 2 and IA 3 (spec 44 §29): IA 1 only hits next to it
    members[0].2.ia = 2;
    let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members, &cells()).unwrap();
    fight.set_ready(1, true);
    let far: Vec<i32> = cells().into_iter().filter(|&c| g.distance(200, c) == 6).collect();
    let farther: Vec<i32> = cells().into_iter().filter(|&c| g.distance(200, c) >= 8).collect();
    set_cell(&mut fight, MONSTER, far[0]);
    set_cell(&mut fight, MONSTER - 1, farther[0]);
    fight.pass(1, &g, &table);
    let d = g.distance(fight.cell_of(MONSTER), 200);
    assert!((2..=3).contains(&d), "the monster stands at distance {d}");
    // the monster has 6 AP (its maximum): the walk-in cast repeats on the same cell while the AP pays (spec 44 §32)
    assert_eq!(life_of(&fight, 1), 42, "two casts of 4 on the character, and nothing else reached it");
    let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert_eq!(monster.ap, 0, "the two casts spent the 6 AP");
}

#[test]
fn a_monster_too_close_for_its_spell_does_not_step_back_yet() {
    // spec 44 §32: the step back of the old chain is not in the game's read, so IA 2 leaves it out
    let g = grid();
    // Spell 7 has a minimum range of 2: from the character's neighbour the monster must step back first.
    let table = SpellTable::parse("7:1:3:2:3:0:100,4,4\n").unwrap().with_types("7:0\n").unwrap();
    let mut members = members();
    members[0].2.spells = vec![(7, 1)];
    // ranged casts walk into reach only in IA 2 and IA 3 (spec 44 §29): IA 1 only hits next to it
    members[0].2.ia = 2;
    let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members, &cells()).unwrap();
    fight.set_ready(1, true);
    let near: Vec<i32> = cells().into_iter().filter(|&c| g.distance(200, c) == 1).collect();
    let farther: Vec<i32> = cells().into_iter().filter(|&c| g.distance(200, c) >= 8).collect();
    set_cell(&mut fight, MONSTER, near[0]);
    set_cell(&mut fight, MONSTER - 1, farther[0]);
    fight.pass(1, &g, &table);
    let d = g.distance(fight.cell_of(MONSTER), 200);
    assert_eq!(d, 1, "it stays next to the character: no step back is ported");
    assert_eq!(life_of(&fight, 1), 50, "the spell does not reach from there, and the monster does not hit by melee");
}

#[test]
fn a_monster_without_a_damage_spell_does_not_hurt() {
    // the game has no hit without a spell
    let g = grid();
    let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
    fight.set_ready(1, true);
    let next = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, next);
    set_cell(&mut fight, MONSTER - 1, cells().into_iter().find(|&c| g.distance(200, c) >= 8).unwrap());
    fight.pass(1, &g, &SpellTable::parse("").unwrap());
    assert_eq!(life_of(&fight, 1), 50);
}

#[test]
fn a_monster_of_an_ai_not_ported_does_nothing_in_its_turn() {
    // the game's blank AI: the turn ends at once, even with a spell that reaches
    let g = grid();
    let table = SpellTable::parse("7:1:3:1:1:0:100,4,4\n").unwrap();
    let mut members = members();
    for m in &mut members {
        m.2.ia = 0;
        m.2.spells = vec![(7, 1)];
    }
    let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members, &cells()).unwrap();
    fight.set_ready(1, true);
    set_cell(&mut fight, MONSTER, next_to(&g, 200));
    let before = fight.cell_of(MONSTER - 1);
    let out = fight.pass(1, &g, &table);
    assert_eq!(life_of(&fight, 1), 50);
    assert_eq!(fight.cell_of(MONSTER - 1), before, "no walk either");
    assert!(out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(id) if *id == MONSTER)));
}

#[test]
fn a_joiner_gets_the_states_of_every_fighter_monsters_first() {
    let (_g, mut fight) = started();
    assert!(fight.resent_states().is_empty(), "no state, no packet");
    root(&mut fight, MONSTER);
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().states.insert(8, 1);
    let sent = fight.resent_states();
    assert_eq!(
        sent,
        vec![
            game(Some(7), FightAction::State { caster: MONSTER, target: MONSTER, state: 6, on: true }),
            game(Some(7), FightAction::State { caster: 1, target: 1, state: 8, on: true }),
        ]
    );
}

#[test]
fn a_monster_with_a_forbidding_state_does_not_launch_the_spell() {
    let table = SpellTable::parse("9:1:2:1:1:0:99,10,10\n").unwrap().with_targets("9:1:-:-:0:0:0:0:0:0:-:8\n").unwrap();
    let level = table.level(9, 1).unwrap().clone();
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    assert!(fight.monster_may_launch(MONSTER, 9, &level, Some(200)), "without the state it may");
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.insert(8, 3);
    assert!(!fight.monster_may_launch(MONSTER, 9, &level, Some(200)));
    assert!(!fight.may_cast_at(&g, MONSTER, 9, &level, 200), "the AI's check refuses it too");
}

#[test]
fn a_monster_with_the_needed_state_may_launch_only_with_it() {
    let table = SpellTable::parse("9:1:2:1:1:0:99,10,10\n").unwrap().with_targets("9:1:-:-:0:0:0:0:0:0:6:-\n").unwrap();
    let level = table.level(9, 1).unwrap().clone();
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    assert!(!fight.monster_may_launch(MONSTER, 9, &level, Some(200)));
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.insert(6, 1);
    assert!(fight.monster_may_launch(MONSTER, 9, &level, Some(200)));
}

#[test]
fn a_shield_counts_down_on_its_caster_turn_and_a_monster_buff_of_zero_turns_lasts() {
    let (_, mut fight) = started();
    // a shield spell (1) cast by the character on the monster: one more turn, counted at the character's turns
    let b = fight.add_buff(MONSTER, 1, 265, 10, 1, 1);
    assert_eq!(b.turns, 2);
    fight.end_turn_buffs(MONSTER);
    assert_eq!(fight.fighters[1].buffs.len(), 1, "the wearer's turn does not count it");
    fight.end_turn_buffs(1);
    fight.end_turn_buffs(1);
    assert!(fight.fighters[1].buffs.is_empty());
    // a monster's buff of 0 turns, cast by another: -1, never goes
    let b = fight.add_buff(MONSTER, 1, 126, 5, 0, 900);
    assert_eq!(b.turns, -1);
    for _ in 0..5 {
        fight.end_turn_buffs(MONSTER);
    }
    assert_eq!(fight.fighters[1].buffs.len(), 1);
}

#[test]
fn a_buff_of_a_shield_cast_on_a_monster_announces_one_turn_less_than_it_lasts() {
    let (_g, mut fight) = started();
    let e = spells::Effect { turns: 2, ..spells::Effect::new(117, 2, 2) };
    let out = fight.buff_effect(1, MONSTER, &e, 2, 1, 7);
    let gie = BuffPacket {
        effect: 117,
        target: MONSTER,
        fields: vec!["2".into(), "".into(), "".into(), "".into()],
        duration: 2,
        spell: 1,
    };
    assert!(out.contains(&ServerMessage::FightBuff(gie)));
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs[0].turns, 3);
}

#[test]
fn the_788_gains_the_whole_damage_from_a_monster_and_the_gains_are_kept_per_fighter() {
    let (_g, mut fight) = started();
    monster_with_life(&mut fight, 50);
    fight.put_reacting(MONSTER, 1, &line_788(118, 100), 900);
    let (_, out) = fight.on_hit_buffs(MONSTER, 1, 7, 1, 900, 10);
    let gain = game(Some(1), FightAction::Buff { effect: 118, caster: MONSTER, target: 1, value: 10, turns: 5 });
    assert!(out.contains(&gain), "a monster gives the whole damage");
    assert_eq!(fight.punishment_of(1, 118), 10, "the gain is kept on the character");
    assert_eq!(fight.punishment_of(MONSTER, 118), 0, "and not on the monster");
}

#[test]
fn the_buffs_of_the_characters_come_before_the_monsters_and_a_fight_long_buff_is_announced_with_999() {
    let (_g, mut fight) = started_two();
    fight.add_buff(FIRST_MONSTER_ID, 1, 126, 5, -1, 900);
    fight.add_buff(2, 1, 126, 40, 2, 901);
    let targets: Vec<(i64, i64)> = fight
        .resent_buffs()
        .into_iter()
        .filter_map(|m| match m {
            ServerMessage::FightBuff(b) => Some((b.target, b.duration)),
            _ => None,
        })
        .collect();
    assert_eq!(targets, vec![(2, 2), (FIRST_MONSTER_ID, 999)]);
}

#[test]
fn the_character_has_no_friend_among_the_monsters_and_an_unknown_id_has_none() {
    let (_g, fight) = started();
    let g = grid();
    assert_eq!(fight.nearest_friend_no_summon(&g, 1), None);
    assert_eq!(fight.nearest_friend_no_summon(&g, 424242), None);
}

#[test]
fn a_monster_steps_away_from_its_foe_and_never_further_than_its_mp() {
    let (g, mut fight) = started();
    set_cell(&mut fight, FIRST_MONSTER_ID, 300);
    set_cell(&mut fight, 1, next_to(&g, 300));
    let before = g.distance(300, fight.cell_of(1));
    let walk = fight.far_from_foes(&g, FIRST_MONSTER_ID);
    assert!(!walk.is_empty() && walk.len() <= 3, "walk {walk:?}");
    let last = *walk.last().unwrap();
    assert!(g.distance(last, fight.cell_of(1)) > before);
    assert!(!walk.contains(&fight.cell_of(1)));
}

#[test]
fn a_monster_without_foes_or_without_mp_does_not_walk() {
    let (g, mut fight) = started();
    // The character is the only foe of the second monster's team; with it dead there is none left.
    set_life(&mut fight, 1, 0);
    assert!(fight.far_from_foes(&g, FIRST_MONSTER_ID).is_empty());
    set_life(&mut fight, 1, 50);
    fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().mp = 0;
    assert!(fight.far_from_foes(&g, FIRST_MONSTER_ID).is_empty());
}

#[test]
fn a_monster_walks_towards_a_far_goal_and_spends_its_mp() {
    let (g, mut fight) = started();
    set_cell(&mut fight, FIRST_MONSTER_ID, 300);
    set_cell(&mut fight, 1, cell_at(&g, 300, 6));
    fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().mp = 3;
    let mut out = Vec::new();
    assert!(fight.move_near(&g, FIRST_MONSTER_ID, 1, 1, &mut out));
    let me = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID).unwrap();
    assert_eq!(me.mp, 0);
    assert!(g.distance(me.cell, fight.cell_of(1)) < 6);
    assert!(!out.is_empty());
}

#[test]
fn a_monster_stops_on_the_first_cell_next_to_a_reachable_goal() {
    let (g, mut fight) = started();
    set_cell(&mut fight, FIRST_MONSTER_ID, 300);
    set_cell(&mut fight, 1, cell_at(&g, 300, 3));
    fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().mp = 10;
    let mut out = Vec::new();
    assert!(fight.move_near(&g, FIRST_MONSTER_ID, 1, 1, &mut out));
    let me = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID).unwrap();
    assert_eq!(g.distance(me.cell, fight.cell_of(1)), 1);
    assert!(me.mp > 0, "it stopped next to the goal with MP to spare");
}

#[test]
fn a_monster_next_to_its_goal_or_without_mp_does_not_walk() {
    let (g, mut fight) = started();
    set_cell(&mut fight, FIRST_MONSTER_ID, 300);
    set_cell(&mut fight, 1, next_to(&g, 300));
    fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().mp = 3;
    let mut out = Vec::new();
    assert!(!fight.move_near(&g, FIRST_MONSTER_ID, 1, 1, &mut out));
    set_cell(&mut fight, 1, cell_at(&g, 300, 4));
    fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().mp = 0;
    assert!(!fight.move_near(&g, FIRST_MONSTER_ID, 1, 1, &mut out));
    assert_eq!(fight.cell_of(FIRST_MONSTER_ID), 300);
    assert!(out.is_empty());
}

#[test]
fn a_monster_heal_that_fails_sends_302_and_heals_nothing() {
    let (g, mut fight) = started();
    let table = healing_monster(&mut fight);
    let table = table.with_criticals("9:1:0:1:0:0:-:-:-\n").unwrap();
    set_life(&mut fight, MONSTER, 50);
    let mut out = Vec::new();
    assert!(fight.heal_if_possible(&g, &table, MONSTER, true, 95, 1, &mut out));
    assert_eq!(life_of(&fight, MONSTER), 50, "the failure heals nobody");
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 302, .. })), "GA;302");
}

#[test]
fn a_monster_heals_itself_only_under_the_limit_and_not_above_95_percent() {
    let (g, mut fight) = started();
    let table = healing_monster(&mut fight);
    set_life(&mut fight, MONSTER, 50);
    let mut out = Vec::new();
    assert!(fight.heal_if_possible(&g, &table, MONSTER, true, 95, 1, &mut out));
    assert_eq!(life_of(&fight, MONSTER), 60, "healed, and capped at its maximum life");
    set_life(&mut fight, MONSTER, 58); // 96 percent: over the 95 limit
    assert!(!fight.heal_if_possible(&g, &table, MONSTER, true, 95, 1, &mut out));
    assert_eq!(life_of(&fight, MONSTER), 58);
}

#[test]
fn an_ally_above_the_limit_or_a_monster_without_a_heal_spell_is_not_healed() {
    let (g, mut fight) = started();
    let table = healing_monster(&mut fight);
    set_cell(&mut fight, FIRST_MONSTER_ID - 1, next_to(&g, 300));
    set_life(&mut fight, FIRST_MONSTER_ID - 1, 30);
    for f in fight.fighters.iter_mut().filter(|f| f.id == FIRST_MONSTER_ID - 1) {
        f.max_life = 60;
    }
    set_cell(&mut fight, MONSTER, 300);
    let mut out = Vec::new();
    // 30 of 60 is 50 percent: not under a limit of 40
    assert!(!fight.heal_if_possible(&g, &table, MONSTER, false, 40, 1, &mut out));
    assert_eq!(life_of(&fight, FIRST_MONSTER_ID - 1), 30);
    // no heal spell at all
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells.clear();
    assert!(!fight.heal_if_possible(&g, &table, MONSTER, false, 95, 1, &mut out));
    assert!(out.is_empty());
}

#[test]
fn a_range_zero_attack_on_a_next_foe_is_launched_from_the_monster_cell() {
    let (g, mut fight, table) = range_zero_fight();
    let next = g.neighbor(200, 3, true);
    set_cell(&mut fight, MONSTER, next);
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    let level = table.level(7, 1).unwrap();
    assert_eq!(fight.attack_cell(&g, MONSTER, 1, 7, level), Some(next), "from its own cell, not the foe's");
    let items = fight.ia2_reach_items(&g, &table, MONSTER);
    assert!(items.contains(&Ia1Item::Cast { goal: 1, spell: 7, level: 1 }));
    let mut out = Vec::new();
    assert!(fight.ia1_do(&g, &table, MONSTER, Ia1Item::Cast { goal: 1, spell: 7, level: 1 }, 1, &mut out));
    assert!(!out.is_empty(), "the launch is sent");
}

#[test]
fn a_line_spell_is_not_listed_when_the_monster_can_walk_next_to_the_foe() {
    // two cells from the hero, path of two steps and PM 1: the game's is 1, not above the PM (spec 44 §70)
    let (g, mut fight, table) = spell_fight(8, "8:1:3:1:3:0:6,1,1\n", None);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 2));
    set_mp_ap(&mut fight, MONSTER, 1, 6);
    assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
}

#[test]
fn a_teleport_is_not_refused_for_the_sight_of_the_monster() {
    // the level needs sight and the hero stands between the monster and the landing cell, so the sight is blocked
    // (checked first); the game's teleport has no sight test, so the landing is listed and taken (spec 44, R9-OURS)
    let (g, mut fight, table) = spell_fight(9, "9:1:3:0:4:1:4,1,1\n", None);
    let (monster_cell, landing) = (along(&g, 200, 3, 3), along(&g, 200, 3, 1));
    set_cell(&mut fight, 1, along(&g, 200, 3, 2));
    set_cell(&mut fight, MONSTER, monster_cell);
    set_mp_ap(&mut fight, MONSTER, 0, 6);
    assert!(!fight.sight_clear_from(&g, MONSTER, monster_cell, landing), "the hero blocks the sight");
    let item = Ia1Item::TeleportCast { goal: 1, spell: 9, level: 1, cell: landing };
    let mut out = Vec::new();
    assert!(fight.ia1_do(&g, &table, MONSTER, item, 1, &mut out));
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().cell, landing);
}

#[test]
fn a_teleport_is_not_listed_for_a_foe_next_to_the_monster() {
    let (g, mut fight, table) = spell_fight(9, "9:1:3:0:4:0:4,1,1\n", None);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 1));
    set_mp_ap(&mut fight, MONSTER, 0, 6);
    assert!(!fight.ia2_reach_items(&g, &table, MONSTER).iter().any(|i| matches!(i, Ia1Item::TeleportCast { .. })));
}

#[test]
fn a_monster_does_not_choose_a_line_only_spell_off_a_diagonal() {
    let (g, mut fight, table) = spell_fight(8, "8:1:3:1:3:0:-\n", Some("8:1:-:-:1:0:0:0:0:0\n"));
    let off = g.neighbor(along(&g, 200, 1, 2), 3, true);
    assert!(sight::straight_direction(&g, off, 200).is_none());
    set_mp_ap(&mut fight, MONSTER, 0, 6);
    set_cell(&mut fight, MONSTER, off);
    assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 2));
    assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
}

#[test]
fn a_monster_does_not_choose_spell_67_without_the_sight_from_its_neighbour() {
    let (mut g, mut fight, table) = spell_fight(67, "67:1:3:1:3:0:-\n", None);
    for c in &mut g.cells {
        c.free_sight = true;
    }
    // the monster three cells away; its neighbour towards the hero is two cells away, and the cell next to the hero
    // blocks the sight from there
    let three_away = along(&g, 200, 3, 3);
    let blocked = along(&g, 200, 3, 1);
    set_cell(&mut fight, MONSTER, three_away);
    set_mp_ap(&mut fight, MONSTER, 0, 6);
    let item = Ia1Item::Cast { goal: 1, spell: 67, level: 1 };
    assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&item), "the sight is open: listed");
    g.cells[blocked as usize].free_sight = false;
    assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&item), "the sight is blocked: not listed");
}

#[test]
fn get_influence_counts_each_branch_of_the_game() {
    // the jet 2d5+1 has a middle of 7 ((1 + 5) / 2 * 2 + 1) and a maximum of 11 (2 * 5 + 1)
    assert_eq!(influence_of("91,4,4,0,100,2d5+1"), 500 * 7, "91 to 100: 500 times the middle");
    assert_eq!(influence_of("101,4,4,0,100,2d5+1"), 1000 * 11, "101: 1000 times the maximum");
    assert_eq!(influence_of("168,4,4,0,100,2d5+1"), 1500 * 11, "168: 1500 times the maximum");
    assert_eq!(influence_of("950,4,4,0,100,0d0+0"), 2500, "950: 2500 whatever the jet");
    assert_eq!(influence_of("1,4,4,0,100,2d5+1"), 7, "any other id: the middle");
    assert_eq!(influence_of("91,4,4,0,100,0d0+0"), 0, "a jet of 0d0+0 gives no influence");
}

#[test]
fn get_buff_spell_takes_the_most_influence_keeps_the_first_of_equals_and_takes_a_negative_alone() {
    let (g, mut fight) = started();
    // 132 is +2000 and 150 is -2000, both fixed; spell 11 needs 99 AP and can never be cast here
    let table = SpellTable::parse(
        "9:1:2:0:1:0:132,1,1,0,100,0d0+0\n10:1:2:0:1:0:150,1,1,0,100,0d0+0\n11:1:99:0:1:0:132,1,1,0,100,0d0+0\n12:1:2:0:1:0:132,1,1,0,100,0d0+0\n",
    )
    .unwrap()
    .with_types("9:1\n10:1\n11:1\n12:1\n")
    .unwrap();
    let near = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, near);
    let mut pick = |spells: Vec<(u32, u8)>| {
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells = spells;
        let fight = &fight;
        fight.get_buff_spell(&g, &table, MONSTER, 1)
    };
    assert_eq!(pick(vec![(10, 1), (9, 1)]), Some((9, 1)), "the +2000 beats the -2000");
    assert_eq!(pick(vec![(9, 1), (12, 1)]), Some((9, 1)), "equal influences: the first in the list");
    assert_eq!(pick(vec![(11, 1), (10, 1)]), Some((10, 1)), "a spell with no AP is skipped, the -2000 is still chosen");
    assert_eq!(pick(vec![(10, 1)]), Some((10, 1)), "a negative influence is chosen when it is the only one");
}

#[test]
fn the_monster_cell_search_does_not_find_a_carried_fighter_on_its_carriers_cell() {
    // the hero (1) carries the monster on its own cell: the monster is not found there as a foe, and the hero, the
    // carrier, is found for the monster's team (spec 47 §27, rule 3)
    let (g, mut fight) = started();
    let near = next_to(&g, 200);
    let team = fight.fighters.iter().find(|f| f.id == 1).unwrap().team;
    set_cell(&mut fight, MONSTER, 200);
    link_carry(&mut fight, 1, MONSTER);
    assert_eq!(fight.enemy_fighter_around(&g, near, team, false), Some(vec![]));
    assert_eq!(fight.enemy_fighter_around(&g, near, team, true), None);
    let monster_team = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().team;
    assert_eq!(
        fight.enemy_fighter_around(&g, near, monster_team, false),
        Some(vec![1]),
        "the carrier is the one found on its cell"
    );
}

#[test]
fn a_ia100_next_to_its_foe_casts_on_it_and_its_turn_ends_with_its_ap() {
    let (g, mut fight, table) = ia100_fight(0, 3);
    let hero_cell = fight.cell_of(1);
    set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
    let dbg = fight.pass(1, &g, &table);
    eprintln!("DBG {:?}", dbg);
    eprintln!(
        "DBGF {:?}",
        fight
            .fighters
            .iter()
            .map(|f| (f.id, f.team, f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .collect::<Vec<_>>()
    );
    let hero = fight.fighters.iter().find(|f| f.id == 1).unwrap();
    assert!(hero.life < 50, "the IA 100 monster did not hit its foe next to it");
    let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert_eq!(m.ap, 0, "the one cast costs the 3 AP");
    assert_eq!(m.cell, next_to(&g, hero_cell), "it stays where it is");
}

#[test]
fn a_ia100_walks_to_its_foe_on_its_mp_and_then_casts() {
    // phase 0 walks two steps (3 away from the hero, 1 from it), then phase 1 casts
    let (g, mut fight, table) = ia100_fight(0, 3);
    let hero_cell = fight.cell_of(1);
    set_cell(&mut fight, MONSTER, along(&g, hero_cell, 3, 3));
    fight.pass(1, &g, &table);
    let hero = fight.fighters.iter().find(|f| f.id == 1).unwrap();
    assert!(hero.life < 50, "the IA 100 monster did not reach and hit its foe");
    let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert!(is_next_to(&g, m.cell, hero_cell), "it did not walk next to the hero");
    assert_eq!(m.mp, 1, "two of its three MP went to the walk");
}

#[test]
fn a_ia100_with_one_launch_per_target_goes_on_to_the_other_foe_round_it() {
    // two foes next to the IA 100 monster, 6 AP for two casts of 3: the first on one foe, then the other (spec 44 §77, per target 1)
    let (g, mut fight, table) = ia100_fight(1, 6);
    let ia100 = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, ia100);
    // the hero is on the opposite diagonal of the IA 100 monster; the other foe goes on the next one
    let other = g.neighbor(ia100, 3, false);
    add_clone(&mut fight, 1, 300, other);
    fight.pass(1, &g, &table);
    let hit = |id: i64| fight.fighters.iter().find(|f| f.id == id).unwrap().life < 50;
    assert!(hit(1) && hit(300), "both foes should be hit once: the target changes after a launch");
}

#[test]
fn a_ia100_without_the_one_launch_rule_hits_the_same_foe_again() {
    // the same fight with no per-target limit: the second cast goes to the nearest foe again
    let (g, mut fight, table) = ia100_fight(0, 6);
    let ia100 = next_to(&g, fight.cell_of(1));
    set_cell(&mut fight, MONSTER, ia100);
    // the hero is on the opposite diagonal of the IA 100 monster; the other foe goes on the next one
    let other = g.neighbor(ia100, 3, false);
    add_clone(&mut fight, 1, 300, other);
    fight.pass(1, &g, &table);
    assert!(fight.fighters.iter().find(|f| f.id == 1).unwrap().life < 50);
    assert_eq!(fight.fighters.iter().find(|f| f.id == 300).unwrap().life, 50);
}

#[test]
fn a_hidden_monster_that_walks_sends_no_path_and_still_loses_its_mp() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    // agility 100 against the character's 0: the tackle never draws (spec 47 §21), so the walk is the question here
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().stats =
        FightStats::default().with(crate::items::effect::AGILITY, 100);
    fight.add_buff(MONSTER, 1, 150, 0, 3, 9);
    let mut out = Vec::new();
    let step = g.neighbor(c1, 1, true);
    assert!(fight.walk_steps(&g, MONSTER, 1, &mut out, vec![step]));
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::Movement { .. })), "{out:?}");
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 129, .. })), "{out:?}");
}

/// Makes fighter `id` hidden: the invisibility buff (effect 150), as the spell puts it.
fn hide(fight: &mut Fight, id: i64) {
    let buff = Buff {
        effect: INVISIBILITY_EFFECT,
        value: 0,
        turns: 2,
        caster: id,
        spell: 0,
        spell_level: 0,
        debuffable: true,
        over_time: None,
        on_hit: None,
        state: None,
    };
    fight.fighters.iter_mut().find(|f| f.id == id).unwrap().buffs.push(buff);
}

/// IA 2 and IA 3 keep a hidden foe in the attack list, and cast on a cell guessed around it (spec 44 §89).
#[test]
fn a_hidden_foe_is_attacked_on_a_cell_guessed_around_it() {
    let (g, mut fight, table) = spell_fight(7, "7:1:3:1:8:0:100,4,4\n", None);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 7, level: 1 }));
    hide(&mut fight, 1);
    set_mp_ap(&mut fight, 1, 1, 6);
    let around: Vec<i32> = [1u8, 3, 5, 7].iter().map(|&d| g.neighbor(200, d, true)).collect();
    let items = fight.ia2_reach_items(&g, &table, MONSTER);
    assert!(!items.contains(&Ia1Item::Cast { goal: 1, spell: 7, level: 1 }), "never on its real cell");
    assert!(
        items.iter().any(|i| matches!(i, Ia1Item::CastAt { goal: 1, cell, .. } if around.contains(cell))),
        "a cast on one of the four cells around the foe with 1 MP: {items:?}"
    );
}

/// The ranking of the foes adds the hidden foe's MP to its path (spec 44 §89).
#[test]
fn a_hidden_foe_ranks_after_its_path_plus_its_mp() {
    let (g, mut fight, _table) = spell_fight(7, "7:1:3:1:8:0:100,4,4\n", None);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
    let visible = fight.ia2_foes(&g, MONSTER);
    assert_eq!(visible, vec![(1, None)]);
    hide(&mut fight, 1);
    set_mp_ap(&mut fight, 1, 3, 6);
    let hidden = fight.ia2_foes(&g, MONSTER);
    assert_eq!(hidden.len(), 1);
    assert!(hidden[0].1.is_some(), "a hidden foe comes with its guessed cell");
}
