//! Tests of the movement module of the fight.

use super::*;
use crate::fight::test_support::*;

#[test]
fn the_character_walks_and_pays_mp_for_the_steps() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    let path = compress(&g, 200, &[c1], true).unwrap();
    let out = fight.walk(1, &g, &path);
    assert!(matches!(out[0], ServerMessage::Movement { action: 1, actor: 1, .. }));
    assert_eq!(out[1], game(None, FightAction::Mp { target: 1, delta: -1 }));
    assert_eq!(fight.cell_of(1), c1);
    assert_eq!(fight.fighters[0].mp, 2);
}

#[test]
fn a_walk_is_refused_when_it_costs_more_mp_than_there_is() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, 1, 200);
    fight.fighters[0].mp = 0;
    let path = compress(&g, 200, &[c1], true).unwrap();
    assert_eq!(fight.walk(1, &g, &path), vec![ServerMessage::ActionRefused]);
    assert_eq!(fight.cell_of(1), 200);
}

#[test]
fn a_sure_tackle_cuts_the_walk_and_takes_the_mp_and_the_share_of_ap() {
    // character agility 0 against a foe of 30: the chance is 300 * 25 / 80 - 100 = -7, so every draw tackles
    let (g, mut fight, path) = walk_next_to_foe(30, 3);
    fight.fighters[0].ap = 50;
    let mp = fight.fighters[0].mp;
    let out = fight.walk(1, &g, &path);
    let packet = |kind: i32, text: &str| ServerMessage::GameAction {
        action: None,
        kind,
        fields: vec!["1".to_owned(), text.to_owned()],
    };
    assert_eq!(out, vec![packet(104, ""), packet(129, &format!("1,-{mp}")), packet(102, "1,-3")]);
    assert_eq!(fight.cell_of(1), 200, "the walker does not leave its cell");
    assert_eq!(fight.fighters[0].mp, 0);
    assert_eq!(fight.fighters[0].ap, 47, "50 AP less 50 * -7 / 100 taken without sign");
}

#[test]
fn a_tackle_chance_that_never_draws_lets_the_walk_go_on() {
    // character agility 100 against 0: the chance is 150, above any draw of 0 to 99
    let (g, mut fight, path) = walk_next_to_foe(0, 3);
    fight.fighters[0].stats = FightStats::default().with(crate::items::effect::AGILITY, 100);
    let out = fight.walk(1, &g, &path);
    assert!(matches!(out[0], ServerMessage::Movement { action: 1, actor: 1, .. }), "{out:?}");
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. })));
}

#[test]
fn the_tackle_happens_exactly_when_the_seeded_draw_is_above_the_chance() {
    // both agilities 0: the chance is 50, so a draw of 51 to 99 tackles and a draw of 0 to 50 does not
    let (mut tackled, mut passed) = (0, 0);
    for seed in 1..=60u64 {
        let (g, mut fight, path) = walk_next_to_foe(0, 3);
        fight.seed = seed;
        let draw = (roll(seed ^ TACKLE_SALT ^ u64::from(fight.actions), 0) % 100) as i64;
        let out = fight.walk(1, &g, &path);
        let did_tackle = out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. }));
        assert_eq!(did_tackle, draw > 50, "seed {seed}, draw {draw}");
        if did_tackle {
            tackled += 1;
        } else {
            passed += 1;
        }
    }
    assert!(tackled > 0 && passed > 0, "both outcomes must come out of the seeds: {tackled} and {passed}");
}

#[test]
fn a_rooted_walker_is_not_checked_and_draws_nothing() {
    let (g, mut fight, path) = walk_next_to_foe(30, 3);
    fight.fighters[0].states.insert(ROOTED_STATE, 2);
    let before = fight.actions;
    let out = fight.walk(1, &g, &path);
    assert!(matches!(out[0], ServerMessage::Movement { .. }), "{out:?}");
    assert_eq!(fight.actions, before + 1, "the walk is the only action: no tackle packet took a number");
}

#[test]
fn a_rooted_or_carried_foe_is_not_drawn() {
    for state in [ROOTED_STATE, CARRIED_STATE] {
        let (g, mut fight, path) = walk_next_to_foe(30, 3);
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().states.insert(state, 2);
        let out = fight.walk(1, &g, &path);
        assert!(matches!(out[0], ServerMessage::Movement { .. }), "state {state}: {out:?}");
    }
}

#[test]
fn two_tackle_draws_on_the_same_action_number_are_two_draws() {
    let (_g, mut fight) = started();
    let first = fight.next_tackle_seed();
    let second = fight.next_tackle_seed();
    assert_eq!(first, fight.seed ^ TACKLE_SALT ^ u64::from(fight.actions), "the first draw keeps the §16 seed");
    assert_ne!(first, second, "the second draw of the action takes the next count");
}

#[test]
fn a_swap_cast_trades_only_with_the_first_target_of_its_area() {
    // spell 445 (effect 8) with a circle of radius 2 around the target cell, foes only (target number 3)
    let table = SpellTable::parse("445:1:2:1:5:0:8,0,0,0,100,0d0+0\n").unwrap().with_targets("445:1:C2:3\n").unwrap();
    let known = [Starting { spell: 445, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let (first, second) = (MONSTER, MONSTER - 1);
    let target_cell = next_to(&g, 200);
    set_cell(&mut fight, first, target_cell);
    let second_cell = free_cell_at(&g, &fight, target_cell, 1);
    set_cell(&mut fight, second, second_cell);
    // the first of the two in the fight's order is the one the swap takes
    let swapped = fight.fighters.iter().map(|f| f.id).find(|&id| id == first || id == second).unwrap();
    let untouched = if swapped == first { second } else { first };
    let (swapped_cell, untouched_cell) = (fight.cell_of(swapped), fight.cell_of(untouched));
    let out = fight.cast(1, &g, 445, target_cell, &table, &known);
    let swaps: Vec<_> = out.iter().filter(|m| matches!(m, ServerMessage::GameAction { kind: 4, .. })).collect();
    assert_eq!(
        swaps,
        vec![
            &game(None, FightAction::Displace { kind: 4, actor: 1, target: swapped, cell: CellId(200) }),
            &game(None, FightAction::Displace { kind: 4, actor: 1, target: 1, cell: CellId(swapped_cell as u16) }),
        ],
        "two packets, for the first target only: {out:?}"
    );
    assert_eq!(fight.cell_of(1), swapped_cell, "the caster takes the cell of the first target");
    assert_eq!(fight.cell_of(swapped), 200, "the first target goes to the caster's cell");
    assert_eq!(fight.cell_of(untouched), untouched_cell, "the other foe of the area does not move");
}

#[test]
fn the_swap_trades_the_cells_and_sends_the_two_packets_in_order() {
    let (_g, mut fight) = started();
    let (caster, target) = (FIRST_MONSTER_ID, FIRST_MONSTER_ID - 1);
    set_cell(&mut fight, caster, 250);
    set_cell(&mut fight, target, 265);
    let out = fight.swap(caster, target, SWAP_WITH_ALLY);
    assert_eq!(
        out,
        vec![
            game(None, FightAction::Displace { kind: 4, actor: caster, target, cell: CellId(250) }),
            game(None, FightAction::Displace { kind: 4, actor: caster, target: caster, cell: CellId(265) }),
        ]
    );
    assert_eq!(fight.cell_of(caster), 265);
    assert_eq!(fight.cell_of(target), 250);
}

#[test]
fn the_swap_spells_need_the_right_team_and_the_other_swaps_ignore_it() {
    let (_g, mut fight) = started();
    let (monster, other) = (FIRST_MONSTER_ID, FIRST_MONSTER_ID - 1);
    // the character (team 0) against a monster (team 1)
    assert!(fight.swap(1, monster, SWAP_WITH_ALLY).is_empty(), "438 is not for a foe");
    assert!(fight.swap(monster, other, SWAP_WITH_FOE).is_empty(), "445 is not for an ally");
    assert!(!fight.swap(1, monster, SWAP_WITH_FOE).is_empty(), "445 with a foe");
    assert!(!fight.swap(monster, other, 1000).is_empty(), "other spells do not check the team");
}

#[test]
fn a_rooted_target_refuses_the_three_swap_spells_and_not_the_others() {
    for spell in [SWAP_WITH_ALLY, SWAP_WITH_FOE, SWAP_DETOUR] {
        let (_g, mut fight) = started();
        let (caster, target) =
            if spell == SWAP_WITH_ALLY { (FIRST_MONSTER_ID, FIRST_MONSTER_ID - 1) } else { (1, FIRST_MONSTER_ID) };
        fight.fighters.iter_mut().find(|f| f.id == target).unwrap().states.insert(ROOTED_STATE, 1);
        assert!(fight.swap(caster, target, spell).is_empty(), "spell {spell}");
    }
    let (_g, mut fight) = started();
    fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().states.insert(ROOTED_STATE, 1);
    assert!(!fight.swap(1, FIRST_MONSTER_ID, 1000).is_empty(), "a rooted target does not stop the other swaps");
}

#[test]
fn a_carrying_or_carried_target_refuses_every_swap() {
    for state in [CARRIER_STATE, CARRIED_STATE] {
        let (_g, mut fight) = started();
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().states.insert(state, 1);
        let cell = fight.cell_of(FIRST_MONSTER_ID);
        assert!(fight.swap(1, FIRST_MONSTER_ID, 1000).is_empty(), "state {state}");
        assert_eq!(fight.cell_of(FIRST_MONSTER_ID), cell, "nothing moves");
    }
}

#[test]
fn a_swap_is_refused_by_the_carry_link_of_the_caster_or_of_the_target() {
    // the caster carries the monster; the other monster is free: the caster's link refuses the swap
    let (_g, mut fight) = started();
    link_carry(&mut fight, 1, MONSTER);
    let (old_caster, old_target) = (fight.cell_of(1), fight.cell_of(MONSTER - 1));
    assert!(fight.swap(1, MONSTER - 1, 1000).is_empty(), "the caster carries someone");
    assert_eq!((fight.cell_of(1), fight.cell_of(MONSTER - 1)), (old_caster, old_target));
    // the caster is carried by the monster: the swap is refused by the caster's link
    let (_g, mut fight) = started();
    link_carry(&mut fight, MONSTER, 1);
    assert!(fight.swap(1, MONSTER - 1, 1000).is_empty(), "the caster is carried");
}

#[test]
fn a_carrier_whose_state_a_951_took_still_refuses_the_swap_by_its_link() {
    // the game takes the carrier state only (spec 47 §24, rule 4): the link is still there and refuses the swap
    let (_g, mut fight) = started();
    link_carry(&mut fight, MONSTER, MONSTER - 1);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.remove(&CARRIER_STATE);
    let cell = fight.cell_of(MONSTER);
    assert!(fight.swap(1, MONSTER, 1000).is_empty(), "the link refuses the swap after a 951");
    assert_eq!(fight.cell_of(MONSTER), cell, "nothing moves");
}

#[test]
fn carry_moves_the_target_to_the_caster_cell_with_both_states_and_sends_three_packets() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    let (caster_on, target_on) = carry_packets(1, MONSTER, 1, true);
    let carry = ServerMessage::GameAction { action: Some(1), kind: 50, fields: vec!["1".into(), MONSTER.to_string()] };
    let (a, b, c) = (position_in(&out, &caster_on), position_in(&out, &target_on), position_in(&out, &carry));
    assert!(a < b && b < c, "the order of the carry packets: {out:?}");
    assert_eq!(fight.cell_of(MONSTER), 200, "the target stands on the caster cell");
    assert_eq!(monster_states(&fight).0, vec![(CARRIED_STATE, 1)]);
    assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().states.get(&CARRIER_STATE), Some(&1));
    assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carrying, Some(MONSTER));
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carried_by, Some(1));
}

#[test]
fn carry_with_no_fighter_on_the_cell_sends_nothing() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    let out = fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 50, .. })), "{out:?}");
    assert!(fight.fighters.iter().all(|f| f.carried_by.is_none() && f.carrying.is_none()));
}

#[test]
fn carry_refuses_a_rooted_target_and_sends_nothing() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.insert(ROOTED_STATE, 1);
    let out = fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 50, .. })), "{out:?}");
    assert_eq!(fight.cell_of(MONSTER), c1, "nothing moves");
    assert!(fight.fighters.iter().all(|f| f.carried_by.is_none() && f.carrying.is_none()));
}

#[test]
fn a_carried_fighter_is_off_the_cell_lookups_and_the_carrier_is_found_on_its_cell() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    assert_eq!(fight.fighter_on_cell(200), Some(1), "the carrier is the one on its cell");
    assert!(!fight.fighters.iter().any(|f| f.id == MONSTER && f.carried_by.is_none()));
}

#[test]
fn throw_puts_the_carried_on_a_free_cell_and_sends_the_two_states_off_and_the_throw() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    let free = free_cell_at(&g, &fight, 200, 1);
    let out = fight.cast(1, &g, 51, free, &carry_table(), &carry_known());
    let (caster_off, target_off) = carry_packets(1, MONSTER, 2, false);
    let throw = ServerMessage::GameAction { action: Some(2), kind: 51, fields: vec!["1".into(), free.to_string()] };
    let (a, b, c) = (position_in(&out, &caster_off), position_in(&out, &target_off), position_in(&out, &throw));
    assert!(a < b && b < c, "the order of the throw packets: {out:?}");
    assert_eq!(fight.cell_of(MONSTER), free);
    assert!(fight.fighters.iter().all(|f| f.carried_by.is_none() && f.carrying.is_none()));
    assert!(fight
        .fighters
        .iter()
        .all(|f| !f.states.contains_key(&CARRIER_STATE) && !f.states.contains_key(&CARRIED_STATE)));
}

#[test]
fn throw_on_a_taken_cell_sends_nothing_and_the_carried_stays() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    // a free cell has another fighter put on it: the throw has no cell
    let taken = free_cell_at(&g, &fight, 200, 1);
    set_cell(&mut fight, FIRST_MONSTER_ID - 1, taken);
    let out = fight.cast(1, &g, 51, taken, &carry_table(), &carry_known());
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 51, .. })), "{out:?}");
    assert_eq!(fight.fighter_on_cell(200), Some(1));
    assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carrying, Some(MONSTER));
}

#[test]
fn throw_with_nobody_carried_sends_nothing() {
    let (g, mut fight) = started();
    let free = free_cell_at(&g, &fight, 200, 1);
    let out = fight.cast(1, &g, 51, free, &carry_table(), &carry_known());
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 51, .. })), "{out:?}");
    assert_eq!(fight.cell_of(1), 200);
}

#[test]
fn a_951_on_the_carrier_takes_the_state_off_and_the_link_stays() {
    // the game takes the state only (spec 47 §24, rule 4): the carrier keeps the link to what it carries
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    let take = crate::spells::Effect {
        id: 951,
        min: 0,
        max: 0,
        min_list: Vec::new(),
        max_list: Vec::new(),
        third: 3,
        turns: 0,
        chance: 0,
        dice: None,
    };
    let out = fight.take_state(1, 1, &take, 2);
    assert_eq!(out, vec![game(Some(2), FightAction::State { caster: 1, target: 1, state: CARRIER_STATE, on: false })]);
    assert!(!fight.fighters.iter().find(|f| f.id == 1).unwrap().states.contains_key(&CARRIER_STATE));
    assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carrying, Some(MONSTER));
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carried_by, Some(1));
}

#[test]
fn a_carrier_that_walks_takes_the_carried_fighter_to_the_new_cell_without_a_packet_for_it() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    let out = fight.walk(1, &g, &walk_to(&g, 200, c1));
    assert_eq!(fight.cell_of(1), c1);
    assert_eq!(fight.cell_of(MONSTER), c1, "the carried fighter follows");
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 950, .. })), "{out:?}");
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carried_by, Some(1));
}

#[test]
fn a_carrier_without_the_carried_state_on_the_other_leaves_it_behind() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.remove(&CARRIED_STATE);
    fight.walk(1, &g, &walk_to(&g, 200, c1));
    assert_eq!(fight.cell_of(1), c1);
    assert_eq!(fight.cell_of(MONSTER), 200, "the game checks both states before it moves the carried one");
}

#[test]
fn a_carried_fighter_that_walks_cuts_the_link_after_the_path_and_the_carrier_packet_comes_first() {
    let (g, mut fight) = started();
    // the monster carries the character, which stands on the monster's cell
    let monster_cell = fight.cell_of(MONSTER);
    assert!(fight.carry(MONSTER, 1, 1).len() == 3);
    // the other monster is far away: a foe next to the walker would tackle it (spec 47 §16)
    let far = free_cell_at(&g, &fight, monster_cell, 4);
    set_cell(&mut fight, FIRST_MONSTER_ID - 1, far);
    let to = next_to(&g, monster_cell);
    let out = fight.walk(1, &g, &walk_to(&g, monster_cell, to));
    assert_eq!(out.len(), 4, "{out:?}");
    assert!(matches!(out[0], ServerMessage::Movement { action: 1, actor: 1, .. }));
    assert_eq!(
        out[1],
        game(None, FightAction::State { caster: MONSTER, target: MONSTER, state: CARRIER_STATE, on: false })
    );
    assert_eq!(out[2], game(None, FightAction::State { caster: 1, target: 1, state: CARRIED_STATE, on: false }));
    assert_eq!(out[3], game(None, FightAction::Mp { target: 1, delta: -1 }));
    assert_eq!(fight.cell_of(1), to);
    assert!(fight.fighters.iter().all(|f| f.carried_by.is_none() && f.carrying.is_none()));
    assert!(fight
        .fighters
        .iter()
        .all(|f| !f.states.contains_key(&CARRIER_STATE) && !f.states.contains_key(&CARRIED_STATE)));
}

#[test]
fn a_carried_fighter_whose_walk_is_refused_keeps_the_link() {
    let (g, mut fight) = started();
    let monster_cell = fight.cell_of(MONSTER);
    fight.carry(MONSTER, 1, 1);
    let far = free_cell_at(&g, &fight, monster_cell, 4);
    set_cell(&mut fight, FIRST_MONSTER_ID - 1, far);
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().mp = 0;
    let to = next_to(&g, monster_cell);
    let out = fight.walk(1, &g, &walk_to(&g, monster_cell, to));
    assert_eq!(out, vec![ServerMessage::ActionRefused]);
    assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carried_by, Some(MONSTER));
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carrying, Some(1));
}

#[test]
fn a_carrier_that_dies_by_damage_frees_the_carried_one_on_its_cell_with_the_carried_packet_first() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    set_life(&mut fight, 1, 10);
    let out = fight.apply_effect(&g, FIRST_MONSTER_ID - 1, 1, 200, &damage_effect(50), 1, 0, 4);
    let (caster_off, target_off) = carry_packets(1, MONSTER, 4, false);
    assert!(position_in(&out, &target_off) < position_in(&out, &caster_off), "{out:?}");
    assert_eq!(
        fight.fighter_on_cell(200),
        Some(MONSTER),
        "the freed fighter stands on the cell where its carrier fell"
    );
    assert!(fight.fighters.iter().all(|f| f.carried_by.is_none() && f.carrying.is_none()));
}

#[test]
fn a_carrier_that_lost_its_carrier_state_frees_nobody_when_it_dies() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().states.remove(&CARRIER_STATE);
    set_life(&mut fight, 1, 10);
    let out = fight.apply_effect(&g, FIRST_MONSTER_ID - 1, 1, 200, &damage_effect(50), 1, 0, 4);
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 950, .. })), "{out:?}");
    assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carrying, Some(MONSTER));
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carried_by, Some(1));
}

#[test]
fn a_carried_fighter_that_dies_frees_nothing_as_the_game_does() {
    // spec 47 §25, rule 4: the link stays with the dead fighter; the game sends nothing for it
    let (g, mut fight) = started();
    let monster_cell = fight.cell_of(MONSTER);
    fight.carry(MONSTER, 1, 1);
    set_life(&mut fight, 1, 10);
    let out = fight.apply_effect(&g, FIRST_MONSTER_ID - 1, 1, monster_cell, &damage_effect(50), 1, 0, 2);
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 950, .. })), "{out:?}");
    assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carried_by, Some(MONSTER));
}

#[test]
fn teleport_is_refused_for_a_carrier_and_for_a_carried_fighter_and_works_for_a_free_one() {
    let (g, mut fight) = started();
    let free = free_cell_at(&g, &fight, 200, 1);
    let control = fight.teleport(&g, 1, free, 1);
    assert!(!control.is_empty(), "a free fighter teleports");
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    let free = free_cell_at(&g, &fight, 200, 1);
    assert!(fight.teleport(&g, 1, free, 2).is_empty(), "a carrier does not teleport");
    assert_eq!(fight.cell_of(1), 200);
    // the carried one: the monster carries the character
    let (g, mut fight) = started();
    let monster_cell = fight.cell_of(MONSTER);
    fight.carry(MONSTER, 1, 1);
    let free = free_cell_at(&g, &fight, monster_cell, 1);
    assert!(fight.teleport(&g, 1, free, 2).is_empty(), "a carried fighter does not teleport");
    assert_eq!(fight.cell_of(1), monster_cell);
}

#[test]
fn a_hurt_ally_out_of_reach_is_healed_after_a_walk_in_phase_4() {
    // spec 44 §35, low list: the monster walks into reach of the ally and then casts the heal of range 0 to 1
    let table = SpellTable::parse("12:1:2:0:1:0:108,10,10,0,100,0d0+0\n").unwrap().with_types("12:3\n").unwrap();
    let (g, mut fight) = started();
    let ally = FIRST_MONSTER_ID - 1;
    let far = cells().into_iter().find(|&c| g.distance(fight.cell_of(MONSTER), c) == 5).unwrap();
    set_cell(&mut fight, ally, far);
    set_life(&mut fight, ally, 20);
    ia_2_monster(&mut fight, vec![(12, 1)], 6, 6);
    fight.pass(1, &g, &table);
    assert_eq!(fight.fighters.iter().find(|f| f.id == ally).unwrap().life, 50, "walk, then 3 heals with the AP left");
}

#[test]
fn a_push_moves_the_target_one_cell_away_from_the_caster() {
    // the caster is on 200 and the monster on the cell next to it (direction 1): the push takes it one more cell
    let table = SpellTable::parse("7:1:2:1:1:0:5,1,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let far = step(&g, c1, 1);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), far);
    assert!(out.contains(&game(
        Some(1),
        FightAction::Displace { kind: 5, actor: MONSTER, target: MONSTER, cell: CellId(far as u16) }
    )));
}

#[test]
fn a_push_into_a_fighter_or_a_wall_does_not_move_the_target_and_sends_nothing() {
    let table = SpellTable::parse("7:1:2:1:1:0:5,1,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    // the other monster stands on the cell behind: nothing moves
    set_cell(&mut fight, MONSTER - 1, step(&g, c1, 1));
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), c1);
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 5, .. })));
}

#[test]
fn a_push_toward_a_cell_off_the_diagonal_lines_does_not_move_the_target() {
    // spec 44 §66: a push toward a cell off the caster's diagonal lines has no direction in the game
    let table = SpellTable::parse("7:1:2:1:2:0:5,1,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let off = step(&g, step(&g, 200, 1), 3);
    set_cell(&mut fight, MONSTER, off);
    let out = fight.cast(1, &g, 7, off, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), off, "an off-line target was pushed");
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 5, .. })));
}

#[test]
fn a_pull_moves_the_target_one_cell_towards_the_caster() {
    // the monster is two cells away (on the cell 2 steps from 200): the pull brings it next to the caster
    let table = SpellTable::parse("7:1:2:1:2:0:6,1,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let near = next_to(&g, 200);
    let c2 = step(&g, near, 1);
    set_cell(&mut fight, MONSTER, c2);
    let out = fight.cast(1, &g, 7, c2, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), near);
    assert!(out.contains(&game(
        Some(1),
        FightAction::Displace { kind: 5, actor: 1, target: MONSTER, cell: CellId(near as u16) }
    )));
}

#[test]
fn a_pushed_carrier_sets_the_carried_one_down_on_the_cell_it_left_with_the_packets_in_order() {
    // the monster carries the second monster, both on the cell next to the caster; the push takes the carrier one cell
    let table = SpellTable::parse("7:1:2:1:1:0:5,1,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_cell(&mut fight, MONSTER - 1, c1);
    link_carry(&mut fight, MONSTER, MONSTER - 1);
    let far = step(&g, c1, 1);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), far, "the carrier moved");
    assert_eq!(fight.cell_of(MONSTER - 1), c1, "the carried one stays on the cell the carrier left");
    let displace =
        game(Some(1), FightAction::Displace { kind: 5, actor: MONSTER, target: MONSTER, cell: CellId(far as u16) });
    let carrier_off =
        game(Some(1), FightAction::State { caster: MONSTER, target: MONSTER, state: CARRIER_STATE, on: false });
    let carried_off =
        game(Some(1), FightAction::State { caster: MONSTER - 1, target: MONSTER - 1, state: CARRIED_STATE, on: false });
    let throw =
        ServerMessage::GameAction { action: Some(1), kind: 51, fields: vec![MONSTER.to_string(), c1.to_string()] };
    let (a, b, c, d) = (
        position_in(&out, &displace),
        position_in(&out, &carrier_off),
        position_in(&out, &carried_off),
        position_in(&out, &throw),
    );
    assert!(a < b && b < c && c < d, "the order of the packets: {out:?}");
    assert!(fight.fighters.iter().all(|f| f.carrying.is_none() && f.carried_by.is_none()), "the link is cut");
    assert!(fight
        .fighters
        .iter()
        .all(|f| !f.states.contains_key(&CARRIER_STATE) && !f.states.contains_key(&CARRIED_STATE)));
}

#[test]
fn a_pulled_carrier_sets_the_carried_one_down_on_the_cell_it_left() {
    // the monster and the one it carries stand two cells away; the pull brings the carrier next to the caster
    let table = SpellTable::parse("7:1:2:1:2:0:6,1,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let near = next_to(&g, 200);
    let c2 = step(&g, near, 1);
    set_cell(&mut fight, MONSTER, c2);
    set_cell(&mut fight, MONSTER - 1, c2);
    link_carry(&mut fight, MONSTER, MONSTER - 1);
    let out = fight.cast(1, &g, 7, c2, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), near);
    assert_eq!(fight.cell_of(MONSTER - 1), c2, "the carried one stays on the cell the carrier left");
    assert!(out.contains(&game(
        Some(1),
        FightAction::Displace { kind: 5, actor: 1, target: MONSTER, cell: CellId(near as u16) }
    )));
    assert!(out.contains(&ServerMessage::GameAction {
        action: Some(1),
        kind: 51,
        fields: vec![MONSTER.to_string(), c2.to_string()],
    }));
    assert!(fight.fighters.iter().all(|f| f.carrying.is_none() && f.carried_by.is_none()));
}

#[test]
fn a_rooted_carrier_is_not_moved_and_keeps_the_one_it_carries() {
    let table = SpellTable::parse("7:1:2:1:1:0:5,1,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_cell(&mut fight, MONSTER - 1, c1);
    link_carry(&mut fight, MONSTER, MONSTER - 1);
    root(&mut fight, MONSTER);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), c1, "a rooted carrier was pushed");
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carrying, Some(MONSTER - 1));
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 51, .. })));
}

#[test]
fn a_rooted_target_is_not_pushed_and_the_cast_still_costs_its_ap() {
    let table = SpellTable::parse("7:1:2:1:1:0:5,1,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    root(&mut fight, MONSTER);
    let ap = ap_of(&fight, 1);
    let out = fight.cast(1, &g, 7, c1, &table, &known);
    assert!(ap_of(&fight, 1) < ap, "the cast was refused");
    assert_eq!(fight.cell_of(MONSTER), c1, "a rooted target was pushed");
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 5, .. })));
}

#[test]
fn a_rooted_target_is_not_pulled_and_sends_nothing() {
    let table = SpellTable::parse("7:1:2:1:2:0:6,1,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let near = next_to(&g, 200);
    let c2 = step(&g, near, 1);
    set_cell(&mut fight, MONSTER, c2);
    root(&mut fight, MONSTER);
    let out = fight.cast(1, &g, 7, c2, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), c2, "a rooted target was pulled");
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 5, .. })));
}

#[test]
fn a_teleport_moves_the_caster_to_the_cell_and_a_mix_with_a_hit_is_not_refused() {
    let table = SpellTable::parse("7:1:2:1:3:0:4,1,1\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let near = next_to(&g, 200);
    let c2 = step(&g, near, 1);
    // a teleport needs no fighter on the cell: it goes to the empty cell 2 steps away
    let out = fight.cast(1, &g, 7, c2, &table, &known);
    assert_eq!(fight.cell_of(1), c2);
    assert_eq!(ap_of(&fight, 1), 6 - 2);
    assert!(
        out.contains(&game(Some(1), FightAction::Displace { kind: 4, actor: 1, target: 1, cell: CellId(c2 as u16) }))
    );

    // a teleport mixed with a hit is not refused (the game has no such rule): the caster moves, the hit lands on
    // the cell (target 0: nobody there, so nothing is hit)
    let mixed = SpellTable::parse("7:1:2:1:3:0:4,1,1|96,1,1\n").unwrap();
    let (g, mut fight) = started();
    assert_ne!(fight.cast(1, &g, 7, c2, &mixed, &known), refused());
    assert_eq!(fight.cell_of(1), c2);
}

#[test]
fn each_turn_is_marked_at_its_own_start_and_the_mark_of_the_last_turn_does_not_carry_over() {
    let (g, mut fight) = started_two();
    let table = SpellTable::default();
    let t0 = 1_000_000;
    fight.mark_clock(t0);
    fight.pass(1, &g, &table);
    assert_eq!(fight.order[fight.current], 2);
    fight.mark_clock(t0 + 5_000);
    assert!(!fight.turn_over(t0 + 32_000), "the turn of character 2 began at +5 s");
    assert!(fight.turn_over(t0 + 37_000));
    fight.pass(2, &g, &table);
    assert_eq!(fight.order[fight.current], 1, "the turns come back to character 1");
    fight.mark_clock(t0 + 40_000);
    assert!(!fight.turn_over(t0 + 71_999), "the new turn of character 1 began at +40 s");
    assert!(fight.turn_over(t0 + 72_000));
}

#[test]
fn the_walk_cells_are_walkable_and_free_of_the_other_fighters() {
    let (g, mut fight) = started();
    set_cell(&mut fight, FIRST_MONSTER_ID, 300);
    set_cell(&mut fight, 1, next_to(&g, 300));
    let walk = fight.far_from_foes(&g, FIRST_MONSTER_ID);
    // Every cell on the walk is walkable and free of the other fighters.
    for c in &walk {
        assert!(g.walkable(*c, true));
        assert!(fight.fighters.iter().all(|f| f.id == FIRST_MONSTER_ID || f.cell != *c));
    }
}

#[test]
fn hash_bucket_order_walks_the_buckets_then_the_insertion_order() {
    // -2000 is in bucket 15 and -2001 in bucket 0 of a 16-bucket table, whatever the insertion order
    assert_eq!(hash_bucket_order(&[-2000, -2001]), vec![1, 0]);
    assert_eq!(hash_bucket_order(&[-2001, -2000]), vec![0, 1]);
    // 1 and 17 share bucket 1: the one inserted first is walked first
    assert_eq!(hash_bucket_order(&[17, 1, 2]), vec![0, 1, 2]);
    assert_eq!(hash_bucket_order(&[1, 17, 2]), vec![0, 1, 2]);
    assert_eq!(hash_bucket_order(&[2, 17, 1]), vec![1, 2, 0]);
    // 13 entries make a 32-bucket table: 0 then 16 (buckets 0 and 16), the rest after 12 by bucket
    let keys = [16, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 0];
    let order = hash_bucket_order(&keys);
    assert_eq!(order[0], 12, "key 0 is in bucket 0");
    assert_eq!(order[12], 0, "key 16 is in bucket 16, the last");
    assert!(hash_bucket_order(&[]).is_empty());
}

#[test]
fn a_line_spell_on_a_foe_out_of_walking_reach_is_listed_and_launched_from_the_foe_cell() {
    let (g, mut fight, table) = spell_fight(8, "8:1:3:1:3:0:6,1,1\n", None);
    let two_away = along(&g, 200, 3, 2);
    set_cell(&mut fight, MONSTER, two_away);
    set_mp_ap(&mut fight, MONSTER, 0, 6);
    assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
    let mut out = Vec::new();
    let item = Ia1Item::Cast { goal: 1, spell: 8, level: 1 };
    assert!(fight.ia1_do(&g, &table, MONSTER, item, 1, &mut out));
    assert!(!out.is_empty(), "the launch is sent");
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().ap, 3, "the AP is spent");
}

#[test]
fn a_line_spell_is_not_listed_while_the_foe_is_within_walking_reach() {
    let (g, mut fight, table) = spell_fight(8, "8:1:3:1:3:0:6,1,1\n", None);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 2));
    set_mp_ap(&mut fight, MONSTER, 2, 6);
    assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
}

#[test]
fn a_teleport_is_listed_on_the_cell_next_to_the_foe_and_lands_there() {
    let (g, mut fight, table) = spell_fight(9, "9:1:3:0:4:0:4,1,1\n", None);
    let next_to_foe = along(&g, 200, 3, 1);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
    set_mp_ap(&mut fight, MONSTER, 0, 6);
    let item = Ia1Item::TeleportCast { goal: 1, spell: 9, level: 1, cell: next_to_foe };
    assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&item));
    let mut out = Vec::new();
    assert!(fight.ia1_do(&g, &table, MONSTER, item, 1, &mut out));
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().cell, next_to_foe);
}

#[test]
fn a_teleport_with_a_minimum_range_is_listed_on_its_landing_cell() {
    // minimum range 3, maximum 4: the landing cell is two steps from the monster, under the minimum (spec 44 §70)
    let (g, mut fight, table) = spell_fight(9, "9:1:3:3:4:0:4,1,1\n", None);
    let next_to_foe = along(&g, 200, 3, 1);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
    set_mp_ap(&mut fight, MONSTER, 0, 6);
    let item = Ia1Item::TeleportCast { goal: 1, spell: 9, level: 1, cell: next_to_foe };
    assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&item));
    let mut out = Vec::new();
    assert!(fight.ia1_do(&g, &table, MONSTER, item, 1, &mut out));
    assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().cell, next_to_foe);
}

#[test]
fn the_teleport_landing_is_the_last_free_cell_among_the_first_reach_cells() {
    // the monster is three cells from the hero and the reach is two: the path's first two cells are the ones looked at,
    // so the landing is the cell next to the hero, not the first cell (spec 44 §70, with `a < dist`)
    let (g, mut fight, _table) = spell_fight(9, "9:1:3:0:2:0:4,1,1\n", None);
    set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
    assert_eq!(fight.tp_cell(&g, MONSTER, 1, 2), Some(along(&g, 200, 3, 1)));
}

#[test]
fn move_autour_walks_round_the_target_on_its_mp_and_not_when_next_to_it() {
    let (g, mut fight) = started();
    let hero_cell = fight.cell_of(1);
    let away = along(&g, hero_cell, 3, 3);
    set_cell(&mut fight, MONSTER, away);
    set_mp_ap(&mut fight, MONSTER, 10, 6);
    let mut out = Vec::new();
    assert!(fight.move_autour(&g, MONSTER, 1, 1, &mut out), "the monster has a way round the hero");
    let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert!(is_next_to(&g, m.cell, hero_cell), "it stops next to the hero");
    assert_eq!(m.mp, 8, "two steps spent, the walk to the nearest cell round the hero");

    // with 1 MP it walks only one step and stays out of reach
    set_cell(&mut fight, MONSTER, away);
    set_mp_ap(&mut fight, MONSTER, 1, 6);
    assert!(fight.move_autour(&g, MONSTER, 1, 2, &mut out));
    let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert_eq!(m.mp, 0);
    assert!(!is_next_to(&g, m.cell, hero_cell));
    assert_eq!(g.distance(m.cell, hero_cell), 2, "one step from three away");

    // no MP: nothing
    set_cell(&mut fight, MONSTER, away);
    set_mp_ap(&mut fight, MONSTER, 0, 6);
    assert!(!fight.move_autour(&g, MONSTER, 1, 3, &mut out));
    assert_eq!(fight.cell_of(MONSTER), away);

    // next to the target: nothing
    let near = next_to(&g, hero_cell);
    set_cell(&mut fight, MONSTER, near);
    set_mp_ap(&mut fight, MONSTER, 5, 6);
    assert!(!fight.move_autour(&g, MONSTER, 1, 4, &mut out));
    assert_eq!(fight.cell_of(MONSTER), near);
}

#[test]
fn the_invisibility_puts_its_buff_on_the_target_and_the_packet_carries_the_turns_less_one() {
    let table = SpellTable::parse("9:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n").unwrap();
    let known = [Starting { spell: 9, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 9, c1, &table, &known);
    assert!(has_invisible(&out, 1, MONSTER, 1), "{out:?}");
    assert!(hidden(&fight, MONSTER));
    let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    assert!(m.buffs.iter().any(|b| b.effect == 150 && b.value == 0 && b.turns == 2));
}

fn one_effect_table(spell: u32, line: &str) -> (SpellTable, [Starting; 1]) {
    let table = SpellTable::parse(&format!("{spell}:1:2:1:1:0:{line}\n")).unwrap();
    (table, [Starting { spell, level: 1, place: 1 }])
}

#[test]
fn the_perception_shows_a_hidden_target_for_the_spells_113_and_64_only() {
    for (spell, shows) in [(113u32, true), (64, true), (9, false)] {
        let (table, known) = one_effect_table(spell, "202,0,0,0,0,0,0d0+0");
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.add_buff(MONSTER, MONSTER, 150, 0, 3, 9);
        assert!(hidden(&fight, MONSTER));
        let out = fight.cast(1, &g, spell, c1, &table, &known);
        assert_eq!(hidden(&fight, MONSTER), !shows, "spell {spell}");
        assert_eq!(has_invisible(&out, MONSTER, MONSTER, 0), shows, "spell {spell}: {out:?}");
        assert_eq!(out.iter().any(|m| matches!(m, ServerMessage::FightCells(_))), shows, "spell {spell}");
    }
}

#[test]
fn the_perception_gives_no_packet_for_a_target_that_is_not_hidden() {
    let (table, known) = one_effect_table(113, "202,0,0,0,0,0,0d0+0");
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 113, c1, &table, &known);
    assert!(!has_invisible(&out, MONSTER, MONSTER, 0), "{out:?}");
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::FightCells(_))), "{out:?}");
}

#[test]
fn the_spell_686_shows_its_target_with_packets_even_when_it_is_not_hidden() {
    let (table, known) = one_effect_table(686, "950,0,0,7,3,0,0d0+0");
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    let out = fight.cast(1, &g, 686, c1, &table, &known);
    assert!(fight.fighter_has_state(MONSTER, 7), "the state is put");
    assert!(has_invisible(&out, MONSTER, MONSTER, 0), "the reveal packets go out for a visible target: {out:?}");
    fight.add_buff(MONSTER, MONSTER, 150, 0, 3, 9);
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().ap = 6;
    let out = fight.cast(1, &g, 686, c1, &table, &known);
    assert!(!hidden(&fight, MONSTER));
    assert!(has_invisible(&out, MONSTER, MONSTER, 0), "{out:?}");
}

#[test]
fn a_hidden_fighter_does_not_block_the_sight_of_a_cast_and_a_visible_one_does() {
    let (_, mut fight) = started();
    let g = Grid {
        width: 15,
        height: 17,
        cells: vec![
            retro_game::grid::GridCell { active: true, movement: 2, free_sight: true, ..Default::default() };
            510
        ],
    };
    // two cells in the open sight of each other with a cell in between
    let (from, to, mid) = (0u8..8)
        .find_map(|d| {
            let (from, to) = (along(&g, 200, d, 3), along(&g, 200, d, 1));
            let mid = retro_game::sight::middle_cells(&g, from, to).first().copied()?;
            retro_game::sight::line_of_sight(&g, from, to).then_some((from, to, mid))
        })
        .expect("a pair in open sight");
    for f in fight.fighters.iter_mut().filter(|f| f.id != 1 && f.id != MONSTER) {
        f.life = 0;
    }
    set_cell(&mut fight, 1, 200);
    set_cell(&mut fight, MONSTER, mid);
    set_life(&mut fight, MONSTER, 0);
    assert!(fight.sight_clear_from(&g, 1, from, to), "open sight when nobody is in between");
    set_life(&mut fight, MONSTER, 50);
    assert!(!fight.sight_clear_from(&g, 1, from, to), "a visible fighter in between blocks");
    fight.add_buff(MONSTER, MONSTER, 150, 0, 3, 9);
    assert!(fight.is_fighter_hidden(MONSTER));
    assert!(fight.sight_clear_from(&g, 1, from, to), "a hidden one does not");
}

#[test]
fn a_push_blocked_before_its_first_cell_hurts_the_target_for_three_cells() {
    // the monster stands next to the caster and the cell behind it is taken: none of the 3 cells is walked. The hero's
    // level is 0, so each blocked cell takes 8 (8 plus the draw of 1 to 8 times 0.1)
    let table = SpellTable::parse("7:1:2:1:1:0:5,3,3\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    set_cell(&mut fight, MONSTER - 1, step(&g, c1, 1));
    fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), c1, "no cell is free, so the target does not move");
    let lost = 50 - life_of(&fight, MONSTER);
    assert!((24..=26).contains(&lost), "three blocked cells take 24 to 26, took {lost}");
}

#[test]
fn a_push_blocked_after_two_of_three_cells_hurts_for_one_cell_and_moves_the_target_two() {
    let table = SpellTable::parse("7:1:2:1:1:0:5,3,3\n").unwrap();
    let known = [Starting { spell: 7, level: 1, place: 1 }];
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    set_cell(&mut fight, MONSTER - 1, along(&g, c1, 1, 3));
    fight.cast(1, &g, 7, c1, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), along(&g, c1, 1, 2), "two free cells are walked");
    assert_eq!(life_of(&fight, MONSTER), 42, "one blocked cell takes 8 with the hero's level 0");
}

#[test]
fn a_blocked_push_of_a_summon_uses_its_summoners_level() {
    let (g, mut fight) = started();
    // the summoner is at level 100: each blocked cell takes 8 plus 1d8 times 2, so 10 to 24 for one cell
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().level = 100;
    let sheet = members()[0].2.clone();
    let origin = g.neighbor(200, 5, true);
    let summon = fight.summon(1, &sheet, origin).expect("the summon takes its cell");
    fight.fighters.iter_mut().find(|f| f.id == summon).unwrap().level = 1;
    let c1 = g.neighbor(origin, 5, true);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    set_cell(&mut fight, MONSTER - 1, along(&g, c1, 5, 1));
    fight.displace_target(&g, summon, MONSTER, 1, false, 1, Some((7, 1)));
    let lost = 50 - life_of(&fight, MONSTER);
    assert!((10..=24).contains(&lost), "the summoner's level 100 takes 10 to 24, took {lost}");
}

#[test]
fn the_fighter_behind_a_blocked_push_takes_half_the_damage() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    set_cell(&mut fight, MONSTER - 1, step(&g, c1, 1));
    set_life(&mut fight, MONSTER - 1, 50);
    fight.displace_target(&g, 1, MONSTER, 3, false, 1, Some((7, 1)));
    let lost = 50 - life_of(&fight, MONSTER);
    assert!((24..=26).contains(&lost), "three blocked cells take 24 to 26, took {lost}");
    assert_eq!(50 - life_of(&fight, MONSTER - 1), lost / 2, "the fighter behind takes half");
}

#[test]
fn buff_184_cuts_the_damage_of_a_blocked_push() {
    // one blocked cell takes 8 with the hero's level 0; buff 184 of 7 leaves 1
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    set_cell(&mut fight, MONSTER - 1, step(&g, c1, 1));
    fight.displace_target(&g, 1, MONSTER, 1, false, 1, Some((7, 1)));
    assert_eq!(life_of(&fight, MONSTER), 42, "without the buff one blocked cell takes 8");
    let (g, mut fight) = started();
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    set_cell(&mut fight, MONSTER - 1, step(&g, c1, 1));
    let _ = fight.add_buff(MONSTER, 1, 184, 7, 2, 7);
    fight.displace_target(&g, 1, MONSTER, 1, false, 1, Some((7, 1)));
    assert_eq!(life_of(&fight, MONSTER), 49, "buff 184 of 7 leaves 1 of the 8");
}
