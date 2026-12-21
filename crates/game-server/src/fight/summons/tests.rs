//! Tests of the summons module of the fight.

use super::*;
use crate::fight::test_support::*;

use crate::monsters::Look;

#[test]
fn carry_refuses_a_static_summon_and_sends_nothing() {
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().template = Some(282);
    let out = fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 50, .. })), "{out:?}");
    assert_eq!(fight.cell_of(MONSTER), c1, "nothing moves");
}

#[test]
fn a_summon_that_fails_sends_302_and_summons_nothing() {
    let (g, mut fight) = started();
    let table = summoning_monster(&mut fight, 2).with_criticals("9:1:0:1:0:0:-:-:-\n").unwrap();
    let stand = cells().into_iter().find(|&c| g.distance(200, c) == 4).unwrap();
    set_cell(&mut fight, MONSTER, stand);
    let ally = FIRST_MONSTER_ID - 1;
    fight.fighters.iter_mut().find(|f| f.id == ally).unwrap().mp = 0;
    set_cell(&mut fight, ally, cells().into_iter().find(|&c| g.distance(200, c) == 9).unwrap());
    let out = fight.pass(1, &g, &table);
    assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 302, .. })), "GA;302");
    assert!(fight.fighters.iter().all(|f| f.summoner != Some(MONSTER)), "no summon");
    assert!(fight.launches(MONSTER, 9).is_empty(), "no launch record");
}

#[test]
fn the_summon_cell_is_drawn_among_the_free_cells_in_reach_and_nothing_else_comes_out() {
    // spec 44 §37: the summon reaches 4 to 5 cells, the hero stands 4 from the monster, and the anchor is the hero
    let (g, mut fight) = started();
    let _ = summoning_monster(&mut fight, 2);
    let table = SpellTable::parse("9:1:1:4:5:0:181,39:40,1:2\n").unwrap();
    let stand = cells().into_iter().find(|&c| g.distance(200, c) == 4).unwrap();
    set_cell(&mut fight, MONSTER, stand);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ap = 6;
    let ally = FIRST_MONSTER_ID - 1;
    set_cell(&mut fight, ally, cells().into_iter().find(|&c| g.distance(200, c) == 9).unwrap());
    let free: Vec<i32> = (0..8)
        .map(|d| g.neighbor(200, d, true))
        .filter(|&c| c >= 0 && c != stand && g.walkable(c, true) && c != fight.cell_of(ally))
        .collect();
    let valid: std::collections::BTreeSet<i32> =
        free.iter().copied().filter(|&c| (4..=5).contains(&g.distance(stand, c))).collect();
    let invalid = free.len() - valid.len();
    assert!(!valid.is_empty() && invalid > 0, "the test needs both kinds of free cells");
    let mut seen = std::collections::BTreeSet::new();
    for n in 0..300 {
        for (_, _, cell) in fight.summon_items(&g, &table, MONSTER, n) {
            seen.insert(cell);
        }
    }
    assert_eq!(seen, valid, "every valid free cell can come out and no other one does (spec 44 §37)");
}

#[test]
fn ia_2_summons_next_to_the_nearest_foe_once_while_it_has_room_and_ia_1_does_not() {
    let run = |ia: u8| {
        let (g, mut fight) = started();
        let table = summoning_monster(&mut fight, ia);
        let stand = cells().into_iter().find(|&c| g.distance(200, c) == 4).unwrap();
        set_cell(&mut fight, MONSTER, stand);
        let ally = FIRST_MONSTER_ID - 1;
        fight.fighters.iter_mut().find(|f| f.id == ally).unwrap().mp = 0;
        set_cell(&mut fight, ally, cells().into_iter().find(|&c| g.distance(200, c) == 9).unwrap());
        fight.pass(1, &g, &table);
        let summons: Vec<(i64, i32)> =
            fight.fighters.iter().filter(|f| f.summoner == Some(MONSTER)).map(|f| (f.id, f.cell)).collect();
        (g, fight, table, summons)
    };
    let (g, mut fight, table, summons) = run(2);
    assert_eq!(summons.len(), 1, "IA 2 summons one");
    assert_eq!(g.distance(summons[0].1, 200), 1, "the summon stands next to the character, the nearest foe");
    // with its summon alive, the next turn makes no second one
    fight.pass(1, &g, &table);
    assert_eq!(fight.fighters.iter().filter(|f| f.summoner == Some(MONSTER)).count(), 1, "room is full");
    let (_, _, _, summons) = run(3);
    assert_eq!(summons.len(), 1, "IA 3 summons as IA 2 does");
    let (_, _, _, summons) = run(1);
    assert!(summons.is_empty(), "IA 1 has no summon step");
}

#[test]
fn a_summon_sends_its_actor_line_and_the_new_turn_order() {
    let (_g, mut fight) = started();
    let mut sheet = members()[0].2.clone();
    sheet.look = Look {
        monster: 39,
        grade: 2,
        figure: 1044,
        size: 100,
        colors: ["ff0000".into(), "00ff00".into(), "0000ff".into()],
    };
    let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    let id = fight.summon(1, &sheet, free).expect("summoned");
    let body = format!(
        "+{free};1;0;{id};39;-2;1044^100;2;ff0000;00ff00;0000ff;0,0,0,0;{};{};{};0",
        sheet.life, sheet.ap, sheet.mp
    );
    let order: Vec<String> = fight.order.iter().map(i64::to_string).collect();
    let sent = fight.summon_messages(1, id, &sheet);
    assert_eq!(sent[0].write(), format!("GA;181;1;{body}"));
    assert_eq!(sent[1].write(), format!("GA;999;1;GTL|{}", order.join("|")));
    assert!(fight.summon_messages(1, id + 100, &sheet).is_empty(), "no such fighter, nothing sent");
}

#[test]
fn a_summon_spell_adds_one_summon_on_a_free_cell_up_to_the_limit() {
    // effect 181: a monster of 39 or 40 at grade 1 or 2 (drawn), range 0 to 30, one AP
    let table = SpellTable::parse("9:1:1:0:30:0:181,39:40,1:2\n").unwrap();
    let known = [Starting { spell: 9, level: 1, place: 1 }];
    let sheet = members()[0].2.clone();
    let sheets: BTreeMap<(u32, u8), Sheet> = [((39, 1), sheet.clone()), ((40, 2), sheet)].into_iter().collect();
    let (g, fight) = started();
    let mut fight = fight.with_summon_sheets(sheets);
    let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    let out = fight.cast(1, &g, 9, free, &table, &known);
    assert!(out.iter().any(|m| m.write().starts_with("GA;181;1;+")), "{out:?}");
    let summons: Vec<&Fighter> = fight.fighters.iter().filter(|f| f.summoner == Some(1)).collect();
    assert_eq!(summons.len(), 1, "one summon");
    assert_eq!((summons[0].cell, summons[0].team), (free, 0));
    // the limit of the character is one summon alive: the second is not made
    let other = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    let out = fight.cast(1, &g, 9, other, &table, &known);
    assert!(!out.iter().any(|m| m.write().starts_with("GA;181")), "{out:?}");
    assert_eq!(fight.fighters.iter().filter(|f| f.summoner == Some(1)).count(), 1);
    // a cell with a fighter on it is refused
    let (g, fight) = started();
    let mut fight = fight.with_summon_sheets(BTreeMap::new());
    let out = fight.cast(1, &g, 9, 200, &table, &known);
    assert!(
        !out.iter().any(|m| m.write().starts_with("GA;181")),
        "no sheets and a taken cell, nothing summoned: {out:?}"
    );
}

/// The summons a character may keep alive: one, plus what its worn objects give (effect 182 in its fight stats).
#[test]
fn a_character_with_summon_objects_may_keep_more_summons_alive() {
    let table = SpellTable::parse("9:1:1:0:30:0:181,39:40,1:2\n").unwrap();
    let known = [Starting { spell: 9, level: 1, place: 1 }];
    let sheet = members()[0].2.clone();
    let sheets: BTreeMap<(u32, u8), Sheet> = [((39, 1), sheet.clone()), ((40, 2), sheet)].into_iter().collect();
    let (g, fight) = started();
    let mut fight = fight.with_summon_sheets(sheets);
    assert_eq!(fight.summon_limit(1), 1, "a bare character");
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().stats.add(182, 2);
    assert_eq!(fight.summon_limit(1), 3, "two more from the objects");
    for _ in 0..3 {
        fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().ap = 6;
        let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        fight.cast(1, &g, 9, free, &table, &known);
    }
    assert_eq!(fight.fighters.iter().filter(|f| f.summoner == Some(1)).count(), 3);
}

#[test]
fn a_critical_summon_spell_summons_only_on_a_critical_through_effect_181() {
    // the normal level has no summon; its critical level has effect 181 (spec 43, R7-B3)
    let table =
        SpellTable::parse("9:1:1:0:30:0:100,4,4\n").unwrap().with_criticals("9:1:1:0:0:0:-:-:181,39:40,1:2\n").unwrap();
    let known = [Starting { spell: 9, level: 1, place: 1 }];
    let sheet = members()[0].2.clone();
    let sheets: BTreeMap<(u32, u8), Sheet> = [((39, 1), sheet.clone()), ((40, 2), sheet)].into_iter().collect();
    let (mut criticals, mut normals) = (0, 0);
    let (g, fight) = started();
    let mut fight = fight.with_summon_sheets(sheets);
    for _ in 0..40 {
        // one fight, the summon taken off after each cast, so that each cast draws its own seed
        fight.fighters.retain(|f| f.summoner != Some(1));
        fight.order.retain(|id| fight.fighters.iter().any(|f| f.id == *id));
        fight.fighters[0].ap = 6;
        let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        let out = fight.cast(1, &g, 9, free, &table, &known);
        let critical = out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. }));
        let summoned = out.iter().any(|m| m.write().starts_with("GA;181;1;+"));
        assert_eq!(summoned, critical, "a summon only on a critical: {out:?}");
        if critical {
            criticals += 1;
            let pos = |kind: i32| {
                out.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: k, .. } if *k == kind))
            };
            assert!(pos(300) < pos(301) && pos(301) < out.iter().position(|m| m.write().starts_with("GA;181;")));
        } else {
            normals += 1;
        }
    }
    assert!(criticals > 0 && normals > 0, "{criticals} criticals and {normals} normal casts of 40");
}

#[test]
fn a_summon_takes_the_turn_after_its_summoner_on_a_free_cell_and_a_taken_cell_is_refused() {
    let (_g, mut fight) = started();
    let sheet = members()[0].2.clone();
    let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    assert_eq!(fight.summon(1, &sheet, 200), None, "the character's own cell is taken");
    let id = fight.summon(1, &sheet, free).expect("summoned");
    assert!(id < FIRST_MONSTER_ID, "its id is below the monsters' ids");
    assert_eq!(fight.order[1], id, "right after its summoner");
    assert_eq!(fight.fighters.iter().find(|f| f.id == id).map(|f| (f.team, f.summoner)), Some((0, Some(1))));
}

#[test]
fn a_summon_plays_like_a_monster_against_the_other_team() {
    // the summon is next to the monster: it hits it with its spell for 5 at its turn, the character does not move
    let table = SpellTable::parse("7:1:3:1:1:0:100,5,5\n").unwrap().with_types("7:0\n").unwrap();
    let (g, mut fight) = started();
    let c1 = next_to(&g, 200);
    set_cell(&mut fight, MONSTER, c1);
    set_life(&mut fight, MONSTER, 50);
    let s = cells().into_iter().find(|&c| c != 200 && c != c1 && (g.distance(c, c1) == 1)).unwrap();
    let mut sheet = members()[0].2.clone();
    sheet.spells = vec![(7, 1)];
    sheet.ap = 3; // the AP of one spell: a repeat would cast again (spec 44 §29)
    let id = fight.summon(1, &sheet, s).unwrap();
    let out = fight.pass(1, &g, &table);
    assert_eq!(life_of(&fight, MONSTER), 45);
    assert!(out.iter().any(|m| matches!(m, ServerMessage::ActionStarted(a) if *a == id)), "the summon plays its turn");
}

#[test]
fn a_summon_dies_with_its_summoner() {
    let (_, mut fight) = started();
    let sheet = members()[0].2.clone();
    let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    let id = fight.summon(1, &sheet, free).unwrap();
    set_life(&mut fight, 1, 3);
    hit_of(&mut fight, MONSTER, 1, 96, 50);
    assert_eq!(life_of(&fight, 1), 0);
    assert_eq!(life_of(&fight, id), 0, "the summon dies with its summoner");
    assert_eq!(fight.outcome(), Some(1), "the fight is lost");
}

#[test]
fn a_clone_sends_its_actor_line_and_the_new_turn_order() {
    let (_g, mut fight) = started();
    let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    fight.hero_lines.insert(
        1,
        HeroLine { name: "Brisa".into(), class: 3, figure: 31, size: 100, level: 12, life: 40, ..HeroLine::default() },
    );
    let id = fight.clone_hero(1, free).expect("cloned");
    let sent = fight.clone_messages(1, id);
    assert_eq!(sent.len(), 2);
    let text = sent[0].write();
    assert!(text.starts_with("GA;180;1;+"), "{text}");
    assert!(text.contains(&format!("+{free};1;0;{id};Brisa;3;31^100;")), "{text}");
    assert!(sent[1].write().starts_with("GA;999;1;GTL|"));
    assert!(fight.clone_messages(1, 1).is_empty(), "a character is not a clone");
    assert!(fight.clone_messages(1, id + 100).is_empty(), "no such clone");
}

#[test]
fn a_clone_of_a_character_is_made_after_it_with_its_full_numbers_and_no_spell() {
    // effect 180 (spec 43 R7-J2): the clone copies the character, right after it in the order
    let (_g, mut fight) = started();
    let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    set_life(&mut fight, 1, 4);
    let id = fight.clone_hero(1, free).expect("cloned");
    let me = fight.fighters.iter().find(|f| f.id == 1).unwrap().clone();
    let clone = fight.fighters.iter().find(|f| f.id == id).unwrap();
    assert_eq!((clone.life, clone.max_life), (me.max_life, me.max_life), "full life");
    assert_eq!((clone.ap, clone.mp), (me.max_ap, me.max_mp));
    assert_eq!((clone.cell, clone.team, clone.summoner), (free, 0, Some(1)));
    assert!(clone.clone && clone.spells.is_empty() && clone.ia == 0);
    assert_eq!(clone.stats, me.stats, "the clone takes the characteristics of its character");
    let at = fight.order.iter().position(|&o| o == 1).unwrap();
    assert_eq!(fight.order.get(at + 1), Some(&id), "right after the character");
}

#[test]
fn a_clone_walks_next_to_its_nearest_foe_and_never_casts() {
    // spec 44 §81: the Blocker walks to the foe and stops next to it; a clone has no spell to cast
    let (g, mut fight) = started();
    let table = ia_1_table();
    let (clone, _) = clone_three_steps_from_the_monster(&g, &mut fight);
    fight.fighters.iter_mut().find(|f| f.id == clone).unwrap().ia = 1;
    let out = fight.pass(1, &g, &table);
    let mon = fight.cell_of(MONSTER);
    let me = fight.fighters.iter().find(|f| f.id == clone).unwrap();
    assert_eq!(g.distance(me.cell, mon), 1, "it walked next to the monster");
    assert_eq!(me.ap, me.max_ap, "no AP spent: it cast nothing");
    assert!(!format!("{out:?}").contains("kind: 300"), "no cast of the clone");
    assert!(out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(id) if *id == clone)), "its turn ends");
}

#[test]
fn a_clone_with_no_move_points_stays_where_it_is_and_its_turn_ends() {
    // spec 44 §81: no walk to the foe and no walk round it: the count runs out and nothing moves
    let (g, mut fight) = started();
    let table = ia_1_table();
    let (clone, free) = clone_three_steps_from_the_monster(&g, &mut fight);
    // the move points come back to the maximum at the turn start, so the maximum is the one at zero
    let me = fight.fighters.iter_mut().find(|f| f.id == clone).unwrap();
    (me.mp, me.max_mp) = (0, 0);
    let out = fight.pass(1, &g, &table);
    assert_eq!(fight.cell_of(clone), free, "no move point, no walk");
    assert!(out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(id) if *id == clone)), "its turn ends");
}

#[test]
fn a_clone_is_refused_for_a_monster_a_taken_cell_or_an_unknown_caster() {
    let (_g, mut fight) = started();
    let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    assert_eq!(fight.clone_hero(MONSTER, free), None, "only a character clones");
    assert_eq!(fight.clone_hero(1, 200), None, "the cell of the character is taken");
    assert_eq!(fight.clone_hero(777, free), None, "no such caster");
    assert!(fight.fighters.iter().all(|f| !f.clone), "nothing was made");
}

#[test]
fn casting_effect_180_on_a_character_makes_its_clone_and_sends_both_messages() {
    // the real cast path (spec 43 R8-O3): spell 7 with effect 180 at level 1, cast by the character on an empty cell
    let (g, mut fight) = started();
    let me = fight.cell_of(1);
    let target = along(&g, me, 1, 2);
    fight.hero_lines.insert(
        1,
        HeroLine { name: "Brisa".into(), class: 3, figure: 31, size: 100, level: 12, life: 40, ..HeroLine::default() },
    );
    let table = SpellTable::parse("7:1:0:1:3:0:180,1,1\n").unwrap();
    let out = fight.cast(1, &g, 7, target, &table, &[Starting { spell: 7, level: 1, place: 1 }]);
    let clone = fight.fighters.iter().find(|f| f.clone).expect("a clone was made");
    assert_eq!((clone.cell, clone.summoner), (target, Some(1)));
    let texts: Vec<String> = out.iter().map(|m| m.write()).collect();
    assert!(texts.iter().any(|t| t.starts_with(&format!("GA;180;1;+{target};"))), "{texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("GA;999;1;GTL|")), "{texts:?}");
}

#[test]
fn a_clone_does_not_count_in_the_limit_of_effect_181() {
    // the character may have one summon of 181; its clone does not take that place (no at 180).
    // The effect is given directly, so that the roll of a spell does not decide the test.
    let effect = Effect {
        id: 181,
        min: 39,
        max: 1,
        min_list: vec![39],
        max_list: vec![1],
        third: 0,
        turns: 0,
        chance: 0,
        dice: None,
    };
    let sheet = members()[0].2.clone();
    let sheets: BTreeMap<(u32, u8), Sheet> = [((39, 1), sheet.clone())].into_iter().collect();
    let (_g, fight) = started();
    let mut fight = fight.with_summon_sheets(sheets);
    let first = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    fight.clone_hero(1, first).expect("cloned");
    let other = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    let out = fight.summon_effect(1, &effect, other, 7);
    assert!(out.iter().any(|m| m.write().starts_with("GA;181;1;+")), "the 181 summon is still allowed: {out:?}");
    assert_eq!(fight.fighters.iter().filter(|f| f.summoner == Some(1) && !f.clone).count(), 1);
    // and the limit of one still holds for summons, the clone aside
    let out = fight.summon_effect(
        1,
        &effect,
        cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap(),
        9,
    );
    assert!(out.is_empty(), "the second summon is refused: {out:?}");
}

#[test]
fn a_clone_dies_with_its_character() {
    let (_g, mut fight) = started();
    let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    let id = fight.clone_hero(1, free).unwrap();
    set_life(&mut fight, 1, 3);
    hit_of(&mut fight, MONSTER, 1, 96, 50);
    assert_eq!(life_of(&fight, id), 0, "the clone dies with its character");
    assert_eq!(fight.outcome(), Some(1), "the fight is lost; the clone does not decide it");
}

#[test]
fn the_nearest_friend_that_is_no_summon_is_the_nearest_living_ally() {
    let (g, mut fight) = started();
    // A third monster of the monsters' team, cell far from the first; the second one is nearer.
    let mut far = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID).unwrap().clone();
    far.id = FIRST_MONSTER_ID - 7;
    far.cell = 10;
    fight.fighters.push(far);
    set_cell(&mut fight, FIRST_MONSTER_ID, 300);
    set_cell(&mut fight, FIRST_MONSTER_ID - 1, next_to(&g, 300));
    assert_eq!(fight.nearest_friend_no_summon(&g, FIRST_MONSTER_ID), Some(FIRST_MONSTER_ID - 1));
}

#[test]
fn a_summon_is_a_friend_only_for_a_summon_and_the_nearest_counts_whatever_it_is() {
    let (g, mut fight) = started();
    // A summon of the monsters' team, on the neighbour cell of the first monster: the nearest ally of all.
    let mut summon = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID).unwrap().clone();
    summon.id = FIRST_MONSTER_ID - 2;
    summon.cell = next_to(&g, 300);
    summon.summoner = Some(FIRST_MONSTER_ID);
    fight.fighters.push(summon);
    set_cell(&mut fight, FIRST_MONSTER_ID, 300);
    // A plain monster requester does not get its own summon as a friend; it gets the next living ally.
    assert_ne!(fight.nearest_friend(&g, FIRST_MONSTER_ID), Some(FIRST_MONSTER_ID - 2));
    // A summon requester does, because a summon counts as a friend for a summon.
    fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().summoner = Some(FIRST_MONSTER_ID);
    set_cell(&mut fight, FIRST_MONSTER_ID - 1, 300);
    set_cell(&mut fight, FIRST_MONSTER_ID, 10);
    assert_eq!(fight.nearest_friend(&g, FIRST_MONSTER_ID - 1), Some(FIRST_MONSTER_ID - 2));
}

#[test]
fn a_summon_is_never_a_friend_for_this_ai() {
    let (g, mut fight) = started();
    fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().summoner = Some(FIRST_MONSTER_ID);
    assert_eq!(fight.nearest_friend_no_summon(&g, FIRST_MONSTER_ID), None);
}

#[test]
fn a_monster_without_a_summon_count_does_not_summon() {
    let (g, mut fight) = started();
    let table = summoning_monster(&mut fight, 2);
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().stats = FightStats::default();
    fight.pass(1, &g, &table);
    assert!(fight.fighters.iter().all(|f| f.summoner.is_none()), "no 182: no summon");
    assert_eq!(fight.summon_limit(1), 1, "a character has 1 as base");
}
