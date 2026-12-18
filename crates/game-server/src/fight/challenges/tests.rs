use super::*;
use crate::fight::test_support::*;

/// The monsters of the test fight: -2000 at level 3 and -2001 at level 4.
const LOW: i64 = MONSTER;
const HIGH: i64 = MONSTER - 1;

/// The rows of the game's table, as the importer writes them to `desafios.txt` (the engine keeps none of its own).
const TABLE: [Row; 46] = [
    (1, 40, 40, 2, 0),
    (2, 35, 35, 2, 0),
    (3, 20, 20, 4, 1),
    (4, 10, 10, 5, 1),
    (5, 150, 150, 10, 0),
    (6, 75, 75, 5, 0),
    (7, 15, 15, 1, 0),
    (8, 25, 25, 2, 0),
    (9, 60, 60, 3, 0),
    (10, 35, 35, 10, 1),
    (11, 60, 60, 5, 0),
    (12, 10, 10, 0, 0),
    (14, 15, 15, 1, 0),
    (15, 15, 15, 1, 0),
    (17, 40, 40, 5, 0),
    (18, 25, 25, 5, 0),
    (19, 105, 105, 5, 0),
    (20, 55, 55, 5, 0),
    (21, 20, 20, 5, 0),
    (22, 20, 20, 5, 0),
    (23, 20, 20, 5, 0),
    (24, 70, 70, 5, 0),
    (25, 10, 10, 10, 1),
    (28, 35, 35, 2, 4),
    (29, 35, 35, 2, 4),
    (30, 40, 40, 2, 2),
    (31, 20, 20, 5, 1),
    (32, 40, 40, 2, 1),
    (33, 15, 15, 2, 2),
    (34, 40, 40, 5, 1),
    (35, 10, 10, 10, 1),
    (36, 30, 30, 3, 0),
    (37, 30, 30, 3, 2),
    (38, 70, 70, 5, 0),
    (39, 30, 30, 3, 2),
    (40, 20, 20, 5, 0),
    (41, 15, 15, 3, 0),
    (42, 50, 50, 3, 8),
    (43, 25, 25, 5, 0),
    (44, 30, 30, 3, 16),
    (45, 35, 35, 5, 2),
    (46, 65, 65, 10, 16),
    (47, 90, 90, 8, 0),
    (48, 95, 95, 5, 2),
    (49, 65, 65, 3, 2),
    (50, 1, 1, 0, 0),
];

/// A started fight of the character (id 1) with the challenge `id` alive on it.
fn with(id: u32) -> (Grid, Fight) {
    let (g, mut fight) = started();
    fight.challenges.enabled = true;
    fight.challenges.list = vec![Challenge::new(id, 10, 20)];
    fight.challenges.seen = fight.snapshot();
    fight.hero_lines.insert(1, HeroLine { name: "Brisa".into(), level: 5, sex: 1, ..HeroLine::default() });
    (g, fight)
}

fn verdict(fight: &Fight) -> Verdict {
    fight.challenges.list[0].verdict
}

fn feed(fight: &mut Fight, e: Event) -> Verdict {
    fight.challenge_event(&e);
    verdict(fight)
}

fn kill(fight: &mut Fight, who: i64) {
    set_life(fight, who, 0);
}

fn died(who: i64, killer: Option<i64>) -> Event {
    Event::Died { who, killer }
}

#[test]
fn the_table_has_the_game_rows_and_every_challenge_has_a_rule_or_is_won_at_the_end() {
    assert_eq!(TABLE.len(), 46);
    let ids: BTreeSet<u32> = TABLE.iter().map(|r| r.0).collect();
    assert_eq!(ids.len(), 46);
    assert!(ids.iter().all(|i| (1..=50).contains(i)) && !ids.contains(&13) && !ids.contains(&16));
    assert_eq!(TABLE[2], (3, 20, 20, 4, 1));
}

#[test]
fn the_condition_bits_and_the_special_cases_keep_a_challenge_out() {
    let all = Conditions {
        several_foes: true,
        several_allies: true,
        both_sexes: true,
        even_foes: true,
        more_foes: true,
        boss: None,
        level_gap: true,
        far_foes: true,
        indirect: true,
        solo: false,
        spells: [true; 4],
    };
    assert!(eligible(3, 1, &all) && eligible(36, 0, &all) && eligible(44, 16, &all));
    assert!(!eligible(3, 1, &Conditions { several_foes: false, ..all }));
    assert!(!eligible(37, 2, &Conditions { several_allies: false, ..all }));
    assert!(!eligible(28, 4, &Conditions { both_sexes: false, ..all }));
    assert!(!eligible(42, 8, &Conditions { even_foes: false, ..all }));
    assert!(!eligible(44, 16, &Conditions { more_foes: false, ..all }));
    assert!(!eligible(48, 2, &Conditions { level_gap: false, ..all }));
    assert!(!eligible(36, 0, &Conditions { far_foes: false, ..all }));
    assert!(!eligible(19, 0, &Conditions { indirect: false, ..all }));
    assert!(!eligible(46, 16, &Conditions { solo: true, ..all }));
    for (id, k) in [(7, 0), (12, 1), (14, 2), (15, 3)] {
        let mut spells = [true; 4];
        spells[k] = false;
        assert!(eligible(id, 0, &all) && !eligible(id, 0, &Conditions { spells, ..all }), "challenge {id}");
    }
    assert!(!eligible(5, 0, &Conditions { boss: Some(1045), ..all }));
    assert!(
        !eligible(37, 2, &Conditions { boss: Some(1045), ..all })
            && eligible(3, 1, &Conditions { boss: Some(1045), ..all })
    );
}

#[test]
fn the_draw_takes_one_row_by_the_seed_and_never_two_of_a_group() {
    let rows: Vec<_> = TABLE.iter().copied().filter(|r| MOVING.contains(&r.0)).collect();
    assert_eq!(pick(&rows, 1, 7), pick(&rows, 1, 7));
    assert_eq!(pick(&rows, 3, 7).len(), 1, "one of each group at most");
    let mixed: Vec<_> = TABLE.iter().copied().filter(|r| matches!(r.0, 1 | 2 | 50)).collect();
    let two = pick(&mixed, 2, 3);
    assert!(two.iter().any(|r| r.0 == 50) || two.len() == 1);
    assert!(pick(&[], 1, 1).is_empty());
}

#[test]
fn a_fight_that_asks_for_them_draws_and_shows_a_challenge_at_its_start() {
    let g = grid();
    let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells())
        .unwrap()
        .with_challenges(true)
        .with_challenge_table(TABLE.to_vec());
    let out = fight.set_ready(1, true);
    let shown: Vec<&ServerMessage> = out.iter().filter(|m| matches!(m, ServerMessage::ChallengeShown { .. })).collect();
    assert_eq!(shown.len(), 1);
    assert_eq!(fight.challenges.list.len(), 1);
    let c = &fight.challenges.list[0];
    let row = TABLE.iter().find(|r| r.0 == c.id).unwrap();
    assert_eq!((c.xp, c.drop), (row.1 + row.3 * 2, row.2 + row.3 * 2), "the bonus per monster of the group of two");
    // a fight that did not ask has none
    let (_, plain) = started();
    assert!(plain.challenges.list.is_empty());
}

#[test]
fn the_message_of_a_challenge_with_a_target_carries_it_and_points_at_its_cell() {
    let (_, mut fight) = with(3);
    let mut c = Challenge::new(3, 20, 20);
    fight.start_target(&mut c);
    let target = c.target.unwrap();
    assert!(fight.mob_ids(true).contains(&target));
    assert!(matches!(fight.point_at(Some(target)), Some(ServerMessage::FighterPointed { .. })));
    let (_, mut low) = with(10);
    let mut c = Challenge::new(10, 1, 1);
    low.start_target(&mut c);
    assert_eq!(c.target, Some(LOW), "the lowest level");
    let mut c = Challenge::new(25, 1, 1);
    low.start_target(&mut c);
    assert_eq!(c.target, Some(HIGH), "the highest level");
}

#[test]
fn won_challenges_add_their_percent_to_the_experience_and_to_the_drop_chance() {
    let (_, mut fight) = started();
    let plain = fight.gains(&[(1, 10)]);
    for foe in [LOW, HIGH] {
        set_life(&mut fight, foe, 0);
    }
    fight.challenges.list = vec![Challenge::new(1, 150, 30), Challenge::new(2, 10, 5)];
    fight.challenges.list[0].verdict = Verdict::Won;
    assert_eq!((fight.challenge_xp(), fight.challenge_drop()), (150, 30));
    let reward = crate::monsters::Reward { xp: 100, kamas_min: 1, kamas_max: 1 };
    fight.foes = vec![(3, reward), (4, reward)];
    let with_bonus = fight.gains(&[(1, 10)])[0].xp;
    fight.challenges.list[0].verdict = Verdict::Alive;
    let without = fight.gains(&[(1, 10)])[0].xp;
    assert!(with_bonus > without && without > 0, "{with_bonus} {without} {plain:?}");
    assert_eq!(with_bonus, share_xp_bonus(200, group_factor(7, 10), &[10], 7, None, 150)[0]);
    // the game divides the percent by 100 in whole numbers: a bonus under 100 gives nothing
    let plain_share = share_xp_bonus(200, group_factor(7, 10), &[10], 7, None, 0)[0];
    assert_eq!(share_xp_bonus(200, group_factor(7, 10), &[10], 7, None, 75)[0], plain_share);
    assert_eq!(share_xp_bonus(200, group_factor(7, 10), &[10], 7, None, 99)[0], plain_share);
    assert!(with_bonus >= plain_share * 2 - 1);
}

#[test]
fn a_challenge_lost_says_so_to_the_team_with_the_name_of_the_one_who_lost_it() {
    let (_, mut fight) = with(9);
    let out = fight.challenge_event(&Event::Cast { who: 1, spell: 7 });
    assert_eq!(out[0], ServerMessage::ChallengeResult { challenge: 9, met: false });
    assert_eq!(out[1], ServerMessage::Info { code: "0188".into(), params: Some("Brisa".into()) });
    // and it is not told again
    assert!(fight.challenge_event(&Event::Cast { who: 1, spell: 7 }).is_empty());
}

#[test]
fn challenge_1_asks_for_one_mp_at_most_and_never_none() {
    let (_, mut fight) = with(1);
    fight.challenges.mp_open = 3;
    set_mp_ap(&mut fight, 1, 2, 6);
    assert_eq!(feed(&mut fight, Event::Moved { who: 1, failed: false }), Verdict::Alive);
    set_mp_ap(&mut fight, 1, 1, 6);
    assert_eq!(feed(&mut fight, Event::Moved { who: 1, failed: false }), Verdict::Lost);
    let (_, mut idle) = with(1);
    idle.challenges.mp_open = 3;
    assert_eq!(feed(&mut idle, Event::TurnEnd(1)), Verdict::Lost, "a turn with no step");
    let (_, mut tackled) = with(1);
    tackled.challenges.mp_open = 3;
    assert_eq!(feed(&mut tackled, Event::Moved { who: 1, failed: true }), Verdict::Lost);
}

#[test]
fn challenge_2_asks_for_the_cell_of_the_start_of_every_turn() {
    let (_, mut fight) = with(2);
    feed(&mut fight, Event::TurnStart(1));
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Alive);
    set_cell(&mut fight, 1, 201);
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Lost);
}

#[test]
fn challenge_3_wants_the_target_to_be_the_first_monster_to_die() {
    let (_, mut fight) = with(3);
    fight.challenges.list[0].target = Some(LOW);
    kill(&mut fight, HIGH);
    assert_eq!(feed(&mut fight, died(HIGH, Some(1))), Verdict::Lost);
    let (_, mut right) = with(3);
    right.challenges.list[0].target = Some(LOW);
    kill(&mut right, LOW);
    assert_eq!(feed(&mut right, died(LOW, Some(1))), Verdict::Won);
}

#[test]
fn challenge_4_loses_when_the_target_dies_before_the_last_foe() {
    let (_, mut fight) = with(4);
    fight.challenges.list[0].target = Some(LOW);
    kill(&mut fight, LOW);
    assert_eq!(feed(&mut fight, died(LOW, Some(1))), Verdict::Lost);
    let (_, mut last) = with(4);
    last.challenges.list[0].target = Some(LOW);
    kill(&mut last, HIGH);
    kill(&mut last, LOW);
    assert_eq!(feed(&mut last, died(LOW, Some(1))), Verdict::Alive, "the fight is over: nothing to lose");
}

#[test]
fn challenge_5_loses_on_the_same_spell_twice_in_the_fight() {
    let (_, mut fight) = with(5);
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 7 }), Verdict::Alive);
    feed(&mut fight, Event::TurnStart(1));
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 7 }), Verdict::Lost);
}

#[test]
fn challenge_6_loses_on_the_same_spell_twice_in_one_turn_and_forgets_at_the_next() {
    let (_, mut fight) = with(6);
    feed(&mut fight, Event::Cast { who: 1, spell: 7 });
    feed(&mut fight, Event::TurnStart(1));
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 7 }), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 0 }), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 0 }), Verdict::Lost, "the weapon twice");
}

#[test]
fn challenge_8_asks_every_turn_to_end_with_no_mp_and_no_tackle() {
    let (_, mut fight) = with(8);
    set_mp_ap(&mut fight, 1, 0, 6);
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Alive);
    set_mp_ap(&mut fight, 1, 1, 6);
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Lost);
    let (_, mut tackled) = with(8);
    assert_eq!(feed(&mut tackled, Event::Moved { who: 1, failed: true }), Verdict::Lost);
}

#[test]
fn challenge_9_forbids_spells_but_not_the_weapon() {
    let (_, mut fight) = with(9);
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 0 }), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 7 }), Verdict::Lost);
}

#[test]
fn challenge_10_loses_when_a_higher_level_than_the_target_dies_first_and_picks_the_next_lowest() {
    let (_, mut fight) = with(10);
    fight.challenges.list[0].target = Some(LOW);
    kill(&mut fight, HIGH);
    assert_eq!(feed(&mut fight, died(HIGH, Some(1))), Verdict::Lost);
    let (_, mut right) = with(10);
    right.challenges.list[0].target = Some(LOW);
    kill(&mut right, LOW);
    assert_eq!(feed(&mut right, died(LOW, Some(1))), Verdict::Alive);
    assert_eq!(right.challenges.list[0].target, Some(HIGH));
}

#[test]
fn challenge_11_forbids_the_weapon() {
    let (_, mut fight) = with(11);
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 7 }), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 0 }), Verdict::Lost);
}

#[test]
fn challenge_17_loses_when_a_character_loses_life() {
    let (_, mut fight) = with(17);
    assert_eq!(feed(&mut fight, Event::Lost { by: Some(LOW), target: HIGH }), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Lost { by: Some(LOW), target: 1 }), Verdict::Lost);
}

#[test]
fn challenge_18_loses_on_a_heal_of_an_ally() {
    let (_, mut fight) = with(18);
    assert_eq!(feed(&mut fight, Event::Healed { caster: 1, targets: vec![LOW] }), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Healed { caster: 1, targets: vec![1] }), Verdict::Lost);
}

#[test]
fn challenge_19_loses_when_the_character_kills_with_its_own_cast_in_its_turn() {
    let (_, mut fight) = with(19);
    assert_eq!(feed(&mut fight, died(LOW, None)), Verdict::Alive, "a poison has no killer");
    assert_eq!(feed(&mut fight, died(LOW, Some(1))), Verdict::Lost);
}

#[test]
fn challenge_20_allows_one_element_and_its_steal_and_loses_on_another() {
    let hit = |effect| Event::Hit { caster: 1, spell: 7, targets: vec![LOW], effect };
    let (_, mut fight) = with(20);
    assert_eq!(feed(&mut fight, hit(96)), Verdict::Alive);
    assert_eq!(feed(&mut fight, hit(91)), Verdict::Alive, "the steal of the same element");
    assert_eq!(feed(&mut fight, hit(98)), Verdict::Lost);
    let (_, mut free) = with(20);
    free.challenges.list[0].mark = 96;
    assert_eq!(feed(&mut free, Event::Hit { caster: 1, spell: 435, targets: vec![LOW], effect: 99 }), Verdict::Alive);
    assert_eq!(feed(&mut free, hit(141)), Verdict::Alive, "the kill effect is not an element");
}

#[test]
fn challenges_21_22_and_23_lose_on_mp_ap_and_range_taken_from_a_foe() {
    for (id, kind) in [(21, 0u8), (22, 1), (23, 2)] {
        let (_, mut fight) = with(id);
        let other = (kind + 1) % 3;
        assert_eq!(feed(&mut fight, Event::Drained { caster: 1, kind: other }), Verdict::Alive, "challenge {id}");
        assert_eq!(feed(&mut fight, Event::Drained { caster: 1, kind }), Verdict::Lost, "challenge {id}");
    }
}

#[test]
fn challenge_24_asks_each_character_to_keep_to_one_spell() {
    let (_, mut fight) = with(24);
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 7 }), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 7 }), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 0 }), Verdict::Alive, "the weapon is not a spell");
    assert_eq!(feed(&mut fight, Event::Cast { who: 1, spell: 9 }), Verdict::Lost);
}

#[test]
fn challenge_25_loses_when_a_lower_level_than_the_target_dies_first() {
    let (_, mut fight) = with(25);
    fight.challenges.list[0].target = Some(HIGH);
    kill(&mut fight, LOW);
    assert_eq!(feed(&mut fight, died(LOW, Some(1))), Verdict::Lost);
    let (_, mut right) = with(25);
    right.challenges.list[0].target = Some(HIGH);
    kill(&mut right, HIGH);
    assert_eq!(feed(&mut right, died(HIGH, Some(1))), Verdict::Alive);
    assert_eq!(right.challenges.list[0].target, Some(LOW));
}

#[test]
fn challenge_28_loses_on_a_kill_by_a_man_and_29_by_a_woman() {
    let (_, mut woman) = with(28);
    assert_eq!(feed(&mut woman, died(LOW, Some(1))), Verdict::Alive, "the character of the fight is a woman");
    woman.hero_lines.get_mut(&1).unwrap().sex = 0;
    assert_eq!(feed(&mut woman, died(HIGH, Some(1))), Verdict::Lost);
    let (_, mut man) = with(29);
    man.hero_lines.get_mut(&1).unwrap().sex = 0;
    assert_eq!(feed(&mut man, died(LOW, Some(1))), Verdict::Alive);
    man.hero_lines.get_mut(&1).unwrap().sex = 1;
    assert_eq!(feed(&mut man, died(HIGH, Some(1))), Verdict::Lost);
}

#[test]
fn challenges_30_and_48_lose_when_the_killer_is_above_the_lowest_level_of_the_group() {
    for id in [30, 48] {
        let (_, mut fight) = with(id);
        fight.hero_lines.get_mut(&1).unwrap().level = 3;
        assert_eq!(feed(&mut fight, died(LOW, Some(1))), Verdict::Alive, "challenge {id}: level 3 is the lowest");
        fight.hero_lines.get_mut(&1).unwrap().level = 4;
        assert_eq!(feed(&mut fight, died(HIGH, Some(1))), Verdict::Lost, "challenge {id}");
    }
}

#[test]
fn challenge_31_asks_the_damage_on_one_foe_that_must_be_the_one_killed() {
    let (_, mut fight) = with(31);
    assert_eq!(feed(&mut fight, Event::Lost { by: Some(1), target: LOW }), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Lost { by: Some(1), target: LOW }), Verdict::Alive);
    assert_eq!(feed(&mut fight, died(LOW, Some(1))), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Lost { by: Some(1), target: HIGH }), Verdict::Alive, "a new one may be chosen");
    assert_eq!(feed(&mut fight, Event::Lost { by: Some(1), target: LOW }), Verdict::Lost);
    let (_, mut wrong) = with(31);
    feed(&mut wrong, Event::Lost { by: Some(1), target: LOW });
    assert_eq!(feed(&mut wrong, died(HIGH, Some(1))), Verdict::Lost);
}

#[test]
fn challenge_32_loses_on_damage_to_a_foe_other_than_the_target_and_wins_when_it_dies() {
    let hit = |t| Event::Hit { caster: 1, spell: 7, targets: vec![t], effect: 100 };
    let (_, mut fight) = with(32);
    fight.challenges.list[0].target = Some(LOW);
    assert_eq!(feed(&mut fight, hit(LOW)), Verdict::Alive);
    assert_eq!(feed(&mut fight, hit(HIGH)), Verdict::Lost);
    let (_, mut won) = with(32);
    won.challenges.list[0].target = Some(LOW);
    assert_eq!(feed(&mut won, died(LOW, Some(1))), Verdict::Won);
}

#[test]
fn challenge_33_loses_when_a_character_dies() {
    let (_, mut fight) = with(33);
    assert_eq!(feed(&mut fight, died(LOW, Some(1))), Verdict::Alive);
    assert_eq!(feed(&mut fight, died(1, None)), Verdict::Lost);
}

#[test]
fn challenge_34_draws_a_target_at_each_character_turn_and_forgets_it_at_a_death() {
    let hit = |t| Event::Hit { caster: 1, spell: 7, targets: vec![t], effect: 100 };
    let (_, mut fight) = with(34);
    feed(&mut fight, Event::TurnStart(1));
    let target = fight.challenges.list[0].target.expect("a target");
    let other = if target == LOW { HIGH } else { LOW };
    assert_eq!(feed(&mut fight, hit(target)), Verdict::Alive);
    assert_eq!(feed(&mut fight, hit(other)), Verdict::Lost);
    let (_, mut dead) = with(34);
    dead.challenges.list[0].target = Some(LOW);
    feed(&mut dead, died(LOW, Some(1)));
    assert_eq!(dead.challenges.list[0].target, None);
}

#[test]
fn challenge_35_asks_the_foes_in_the_order_of_the_turns_one_target_after_the_other() {
    let (_, mut fight) = with(35);
    let first = fight.order.iter().copied().find(|&m| fight.is_mob(m)).unwrap();
    fight.challenges.list[0].target = Some(first);
    kill(&mut fight, first);
    assert_eq!(feed(&mut fight, died(first, Some(1))), Verdict::Alive);
    let second = fight.challenges.list[0].target.expect("the next one");
    assert_ne!(second, first);
    kill(&mut fight, first);
    assert_eq!(feed(&mut fight, died(first, Some(1))), Verdict::Lost, "not the target");
}

/// A second character on team 0, far from the others.
fn add_ally(fight: &mut Fight) {
    let mut second = fight.fighters[0].clone();
    second.id = 2;
    second.cell = 50;
    fight.fighters.push(second);
    fight.heroes.push(2);
}

/// A fight with a foe next to the character (cells 200 and the diagonal neighbour).
fn side_by_side(id: u32) -> (Grid, Fight) {
    let (g, mut fight) = with(id);
    set_cell(&mut fight, LOW, next_to(&g, 200));
    set_cell(&mut fight, HIGH, 20);
    (g, fight)
}

#[test]
fn challenge_36_asks_to_end_every_turn_next_to_a_foe() {
    let (_, mut fight) = side_by_side(36);
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Alive);
    let (_, mut far) = with(36);
    set_cell(&mut far, LOW, 20);
    set_cell(&mut far, HIGH, 30);
    assert_eq!(feed(&mut far, Event::TurnEnd(1)), Verdict::Lost);
}

#[test]
fn challenge_37_asks_for_an_ally_next_and_39_for_none() {
    let (_, mut alone) = side_by_side(37);
    assert_eq!(feed(&mut alone, Event::TurnEnd(1)), Verdict::Lost, "only a foe is next");
    let (_, mut hermit) = side_by_side(39);
    assert_eq!(feed(&mut hermit, Event::TurnEnd(1)), Verdict::Alive);
    let (_, mut crowded) = side_by_side(39);
    let mut friend = crowded.fighters[0].clone();
    friend.id = 2;
    friend.cell = next_to(&grid(), 200);
    set_cell(&mut crowded, LOW, 20);
    crowded.fighters.push(friend);
    assert_eq!(feed(&mut crowded, Event::TurnEnd(1)), Verdict::Lost);
}

#[test]
fn challenge_40_loses_when_the_turn_ends_next_to_a_foe() {
    let (_, mut fight) = side_by_side(40);
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Lost);
    let (_, mut far) = with(40);
    set_cell(&mut far, LOW, 20);
    assert_eq!(feed(&mut far, Event::TurnEnd(1)), Verdict::Alive);
}

#[test]
fn challenge_38_loses_when_a_foe_hit_is_still_hurt_at_its_turn() {
    let (_, mut fight) = with(38);
    feed(&mut fight, Event::Hit { caster: 1, spell: 7, targets: vec![LOW], effect: 100 });
    set_life(&mut fight, LOW, 10);
    assert_eq!(feed(&mut fight, Event::TurnStart(HIGH)), Verdict::Alive, "another foe");
    assert_eq!(feed(&mut fight, Event::TurnStart(LOW)), Verdict::Lost);
    let (_, mut dead) = with(38);
    feed(&mut dead, Event::Hit { caster: 1, spell: 7, targets: vec![LOW], effect: 100 });
    kill(&mut dead, LOW);
    assert_eq!(feed(&mut dead, Event::TurnStart(LOW)), Verdict::Alive);
}

#[test]
fn challenge_41_asks_to_end_every_turn_with_no_ap() {
    let (_, mut fight) = with(41);
    set_mp_ap(&mut fight, 1, 3, 0);
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Alive);
    set_mp_ap(&mut fight, 1, 3, 2);
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Lost);
}

#[test]
fn challenge_42_asks_the_foes_to_die_in_pairs_in_a_turn() {
    let (_, mut fight) = with(42);
    feed(&mut fight, died(LOW, Some(1)));
    feed(&mut fight, died(HIGH, Some(1)));
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Alive);
    feed(&mut fight, died(LOW, Some(1)));
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Lost, "one alone");
}

#[test]
fn challenge_43_loses_when_the_character_heals_itself() {
    let (_, mut fight) = with(43);
    assert_eq!(feed(&mut fight, Event::Healed { caster: 1, targets: vec![LOW] }), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::Healed { caster: 1, targets: vec![1] }), Verdict::Lost);
}

#[test]
fn challenge_44_asks_every_character_to_kill_something() {
    let (_, mut fight) = with(44);
    kill(&mut fight, LOW);
    kill(&mut fight, HIGH);
    feed(&mut fight, died(LOW, Some(1)));
    let out = fight.challenges_settle();
    assert_eq!(out[0], ServerMessage::ChallengeResult { challenge: 44, met: true });
    let (_, mut idle) = with(44);
    kill(&mut idle, LOW);
    kill(&mut idle, HIGH);
    let out = idle.challenges_settle();
    assert_eq!(out[0], ServerMessage::ChallengeResult { challenge: 44, met: false });
    let (_, mut dead) = with(44);
    assert_eq!(feed(&mut dead, died(1, None)), Verdict::Lost, "a character that died without a kill");
}

#[test]
fn challenge_45_asks_each_foe_to_be_hit_by_one_character_only() {
    let hit = |caster| Event::Hit { caster, spell: 7, targets: vec![LOW], effect: 100 };
    let (_, mut fight) = with(45);
    assert_eq!(feed(&mut fight, hit(1)), Verdict::Alive);
    assert_eq!(feed(&mut fight, hit(1)), Verdict::Alive);
    add_ally(&mut fight);
    assert_eq!(feed(&mut fight, hit(2)), Verdict::Lost);
}

#[test]
fn challenge_46_asks_each_foe_to_be_hit_by_one_character_and_every_character_to_kill() {
    let hit = |caster| Event::Hit { caster, spell: 7, targets: vec![LOW], effect: 100 };
    let (_, mut fight) = with(46);
    add_ally(&mut fight);
    feed(&mut fight, hit(1));
    assert_eq!(feed(&mut fight, hit(2)), Verdict::Lost);
    let (_, mut idle) = with(46);
    kill(&mut idle, LOW);
    kill(&mut idle, HIGH);
    assert_eq!(idle.challenges_settle()[0], ServerMessage::ChallengeResult { challenge: 46, met: false });
}

#[test]
fn challenge_47_loses_when_a_hurt_character_is_still_hurt_three_turns_later() {
    let (_, mut fight) = with(47);
    set_life(&mut fight, 1, 40);
    feed(&mut fight, Event::Lost { by: Some(LOW), target: 1 });
    assert_eq!(feed(&mut fight, Event::TurnStart(1)), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::TurnStart(1)), Verdict::Alive);
    assert_eq!(feed(&mut fight, Event::TurnStart(1)), Verdict::Lost);
}

#[test]
fn challenge_49_loses_when_a_character_dies() {
    let (_, mut fight) = with(49);
    assert_eq!(feed(&mut fight, died(1, None)), Verdict::Lost);
}

#[test]
fn challenge_50_and_the_challenges_nothing_broke_are_won_when_the_fight_ends() {
    let (_, mut fight) = with(50);
    assert!(fight.challenges_settle().is_empty(), "the fight goes on");
    kill(&mut fight, LOW);
    kill(&mut fight, HIGH);
    let out = fight.challenges_settle();
    assert_eq!(out, vec![ServerMessage::ChallengeResult { challenge: 50, met: true }]);
    assert_eq!(fight.challenge_xp(), 10);
    assert!(fight.challenges_settle().is_empty(), "told once");
}

#[test]
fn a_cast_through_the_watch_reads_the_spell_and_the_life_it_changed() {
    let (g, mut fight, table) = started_with_a_melee_spell();
    fight.challenges.enabled = true;
    fight.challenges.list = vec![Challenge::new(9, 10, 10), Challenge::new(32, 10, 10)];
    fight.challenges.list[1].target = Some(HIGH);
    fight.challenges.seen = fight.snapshot();
    let mine = fight.cell_of(1);
    set_cell(&mut fight, LOW, next_to(&g, mine));
    let target = fight.cell_of(LOW);
    let out = fight.cast_watched(1, &g, 7, target, &table, &[Starting { spell: 7, level: 1, place: 1 }]);
    assert!(out.contains(&ServerMessage::ChallengeResult { challenge: 9, met: false }), "{out:?}");
    assert_eq!(fight.challenges.list[1].verdict, Verdict::Lost, "it hit the foe that was not the target");
}

#[test]
fn passing_the_turn_tells_the_challenges_the_turn_ended() {
    let (g, mut fight) = with(1);
    let out = fight.pass(1, &g, &SpellTable::default());
    assert!(out.contains(&ServerMessage::ChallengeResult { challenge: 1, met: false }), "{out:?}");
}

#[test]
fn the_fight_draws_only_from_the_table_it_is_given() {
    let g = grid();
    // a table of one row: that row is the challenge, with the bonus per monster of the group of two
    let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells())
        .unwrap()
        .with_challenges(true)
        .with_challenge_table(vec![(50, 7, 9, 3, 0)]);
    fight.set_ready(1, true);
    let c = &fight.challenges.list[0];
    assert_eq!((c.id, c.xp, c.drop), (50, 13, 15));
    // no table, no challenge: the engine has no table of its own
    let mut bare = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap().with_challenges(true);
    let out = bare.set_ready(1, true);
    assert!(bare.challenges.list.is_empty());
    assert!(!out.iter().any(|m| matches!(m, ServerMessage::ChallengeShown { .. })));
    // a row whose condition bits do not hold is not drawn
    let mut gated = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells())
        .unwrap()
        .with_challenges(true)
        .with_challenge_table(vec![(3, 20, 20, 4, 2)]);
    gated.set_ready(1, true);
    assert!(gated.challenges.list.is_empty(), "bit 2 asks for several allies and the team is alone");
}

/// A fight with the challenge `id` where the character (1) knows `spell`.
fn with_spell(id: u32, spell: u32) -> (Grid, Fight) {
    let (g, mut fight) = with(id);
    fight.known_spells.insert(1, vec![spell]);
    (g, fight)
}

#[test]
fn challenges_7_12_and_15_are_lost_by_a_turn_that_ends_with_the_spell_ready() {
    for (id, spell) in [(7, 367), (12, 373), (15, 370)] {
        let (_, mut fight) = with_spell(id, spell);
        assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Lost, "challenge {id}");
        let (_, mut other) = with_spell(id, 1);
        assert_eq!(feed(&mut other, Event::TurnEnd(1)), Verdict::Alive, "a character without the spell");
    }
}

#[test]
fn a_spell_waiting_for_its_cooldown_does_not_lose_challenge_7() {
    let (_, mut fight) = with_spell(7, 367);
    fight.fighter_mut(1).unwrap().launched.push(Launch { spell: 367, target: None, cooldown: 2 });
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Alive);
}

#[test]
fn challenge_14_is_lost_only_when_the_spell_was_ready_and_not_cast() {
    let (_, mut fight) = with_spell(14, 101);
    feed(&mut fight, Event::TurnStart(1));
    assert_eq!(feed(&mut fight, Event::TurnEnd(1)), Verdict::Lost);
    let (_, mut cast) = with_spell(14, 101);
    feed(&mut cast, Event::TurnStart(1));
    feed(&mut cast, Event::Cast { who: 1, spell: 101 });
    assert_eq!(feed(&mut cast, Event::TurnEnd(1)), Verdict::Alive);
}
