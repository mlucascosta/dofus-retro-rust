//! Fighter states and invisibility.

use super::*;

/// Whether a fighter is hidden: it carries the invisibility buff. The game's test for a hidden fighter (spec 44 R10, 3).
pub(super) fn is_hidden(f: &Fighter) -> bool {
    f.buffs.iter().any(|b| b.effect == INVISIBILITY_EFFECT)
}

/// Whether the fighter has every state the level needs and none of the states it forbids (spec 47 §8).
pub(super) fn states_allow(f: &Fighter, l: &SpellLevel) -> bool {
    l.needed_states.iter().all(|s| f.states.contains_key(s))
        && !l.forbidden_states.iter().any(|s| f.states.contains_key(s))
}

impl Fight {
    /// Whether fighter `id` has `state` (spec 47): a state kept with any number of turns.
    pub(super) fn fighter_has_state(&self, id: i64, state: i64) -> bool {
        self.fighters.iter().any(|f| f.id == id && f.states.contains_key(&state))
    }

    /// What a cast shows of a hidden caster (spec 43 R11): a spell 0 (the melee blow) reveals it; any other spell shows
    /// the caster's cell to everyone (`Gf`) and the caster stays hidden. Empty for a caster that is not hidden.
    pub(super) fn cast_reveal(&mut self, caster: i64, spell: u32, n: u32) -> Vec<ServerMessage> {
        if !self.fighters.iter().any(|f| f.id == caster && is_hidden(f)) {
            return Vec::new();
        }
        if spell == 0 {
            return self.reveal(caster, spell, n);
        }
        vec![ServerMessage::FighterPointed { fighter: caster, cell: self.cell_of(caster) as u16 }]
    }

    /// Takes the invisibility buff off `id` when `spell` reveals it (spec 43 R11): the fighter's own `GA;150` (actor and
    /// target itself, 0 turns) and its real cell to everyone (`GIC`). Empty when it is not hidden or the spell does not
    /// reveal (see [`NO_REVEAL_SPELLS`]).
    pub(super) fn reveal(&mut self, id: i64, spell: u32, n: u32) -> Vec<ServerMessage> {
        if NO_REVEAL_SPELLS.contains(&spell) || !self.is_fighter_hidden(id) {
            return Vec::new();
        }
        self.reveal_always(id, n)
    }

    /// Whether the fighter `id` is hidden (carries the invisibility buff). Read only; the game's test is the same for
    /// every team (spec 43 R13).
    pub(super) fn is_fighter_hidden(&self, id: i64) -> bool {
        self.fighters.iter().any(|f| f.id == id && is_hidden(f))
    }

    /// The reveal packets without any check (spec 43 R13): the buff goes if there is one, and `GA;150` and `GIC` go out
    /// even for a fighter that is not hidden (the spell 686 does this).
    pub(super) fn reveal_always(&mut self, id: i64, n: u32) -> Vec<ServerMessage> {
        if let Some(f) = self.fighter_mut(id) {
            f.buffs.retain(|b| b.effect != INVISIBILITY_EFFECT);
        }
        vec![
            game(Some(n), FightAction::Invisibility { actor: id, target: id, turns: 0 }),
            ServerMessage::FightCells(vec![(id, CellId(self.cell_of(id) as u16))]),
        ]
    }

    /// Effect 202 (spec 43 R13): for the spells 113 and 64, each hidden target other than the caster shows itself.
    pub(super) fn perception(&mut self, caster: i64, target: i64, spell: u32, n: u32) -> Vec<ServerMessage> {
        if (spell != 113 && spell != 64) || target == caster {
            return Vec::new();
        }
        self.reveal(target, spell, n)
    }

    /// Puts the invisibility buff (effect 150, spec 43 R11) on `target`, with the line's turns and value 0. A line with 0
    /// turns does nothing; the self-invisibility spells put it on the caster for three turns; a hidden fighter and a
    /// carried fighter are skipped (spec 44 R10). The packet is `GA;150` with the turns minus one, to everyone.
    pub(super) fn put_invisibility(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        if e.turns == 0 {
            return Vec::new();
        }
        let (holder, turns) = if SELF_INVISIBILITY_SPELLS.contains(&spell) {
            (caster, SELF_INVISIBILITY_TURNS)
        } else {
            (target, e.turns)
        };
        if self.fighters.iter().any(|f| f.id == holder && (is_hidden(f) || f.carried_by.is_some())) {
            return Vec::new();
        }
        self.add_buff(holder, caster, INVISIBILITY_EFFECT, 0, turns, spell);
        vec![game(Some(n), FightAction::Invisibility { actor: caster, target: holder, turns: i64::from(turns) - 1 })]
    }

    /// Puts the state that the line names (its third value) on `target` (effect 950, spec 47 §4). The state is kept with
    /// the line's turns, and a state with 0 turns is not kept. A line with turns above 0 also puts a 950 buff, which takes
    /// the state off when it ends. The packet goes out in every case; the feiticos 139 skips the foes of the caster.
    pub(super) fn put_state(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        roll: i64,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        let state = e.third;
        if state == -1 {
            return Vec::new();
        }
        let team = |id: i64| self.fighters.iter().find(|f| f.id == id).map(|f| f.team);
        if spell == 139 && team(caster) != team(target) {
            return Vec::new();
        }
        let turns = e.turns;
        if let Some(f) = self.fighter_mut(target) {
            if turns == 0 {
                f.states.remove(&state);
            } else {
                f.states.insert(state, turns);
            }
        }
        if turns > 0 {
            self.add_buff(target, caster, 950, roll, turns, spell);
            if let Some(b) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
                b.state = Some(state);
            }
        }
        vec![game(Some(n), FightAction::State { caster, target, state, on: true })]
    }

    /// Takes the state that the line names (its third value) off `target` (effect 951, spec 47 §6). A target without
    /// the state gets nothing. Else the state goes, and so do the 950 buffs of the target, all of them (the game does).
    pub(super) fn take_state(&mut self, caster: i64, target: i64, e: &Effect, n: u32) -> Vec<ServerMessage> {
        let state = e.third;
        let has = self.fighters.iter().any(|f| f.id == target && f.states.contains_key(&state));
        if !has {
            return Vec::new();
        }
        if let Some(f) = self.fighter_mut(target) {
            f.states.remove(&state);
            f.buffs.retain(|b| b.effect != 950);
        }
        vec![game(Some(n), FightAction::State { caster, target, state, on: false })]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::test_support::*;

    #[test]
    fn a_state_put_with_turns_is_kept_and_its_buff_takes_it_off_when_it_ends() {
        let table = SpellTable::parse("9:1:2:1:1:0:950,0,0,6,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        let put = FightAction::State { caster: 1, target: MONSTER, state: 6, on: true };
        assert!(out.contains(&game(Some(1), put)), "{out:?}");
        assert_eq!(monster_states(&fight), (vec![(6, 2)], true));
        // the state keeps the turns it was put with: the 950 buff is what counts down (spec 47 §4)
        assert!(fight.end_turn_buffs(MONSTER).is_empty(), "the state is still there after one turn");
        assert_eq!(monster_states(&fight), (vec![(6, 2)], true));
        // the packet names the caster in both fields, as the game does (spec 47 §5)
        let lapsed = fight.end_turn_buffs(MONSTER);
        assert_eq!(lapsed, vec![game(None, FightAction::State { caster: 1, target: 1, state: 6, on: false })]);
        assert_eq!(monster_states(&fight), (vec![], false));
    }

    #[test]
    fn a_state_with_zero_turns_is_announced_but_not_kept_and_puts_no_buff() {
        let table = SpellTable::parse("9:1:2:1:1:0:950,0,0,6,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        let put = FightAction::State { caster: 1, target: MONSTER, state: 6, on: true };
        assert!(out.contains(&game(Some(1), put)), "{out:?}");
        assert_eq!(monster_states(&fight), (vec![], false));
    }

    #[test]
    fn a_state_with_negative_turns_lasts_the_whole_fight_without_a_buff() {
        let table = SpellTable::parse("9:1:2:1:1:0:950,0,0,6,-1,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 9, c1, &table, &known);
        assert_eq!(monster_states(&fight), (vec![(6, -1)], false));
        for _ in 0..3 {
            assert!(fight.end_turn_buffs(MONSTER).is_empty());
        }
        assert_eq!(monster_states(&fight), (vec![(6, -1)], false));
    }

    #[test]
    fn effect_951_takes_the_state_off_and_the_950_buffs_with_it_and_leaves_the_others_alone() {
        // spell 9 puts state 6 for 2 turns, spell 11 puts state 7 for 3 turns, spell 10 takes state 6 off
        let table = SpellTable::parse(
            "9:1:2:1:1:0:950,0,0,6,2,0,0d0+0\n11:1:2:1:1:0:950,0,0,7,3,0,0d0+0\n10:1:2:1:1:0:951,0,0,6,0,0,0d0+0\n",
        )
        .unwrap();
        let known = [
            Starting { spell: 9, level: 1, place: 1 },
            Starting { spell: 11, level: 1, place: 2 },
            Starting { spell: 10, level: 1, place: 3 },
        ];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 9, c1, &table, &known);
        fight.cast(1, &g, 11, c1, &table, &known);
        assert_eq!(monster_states(&fight).0, vec![(6, 2), (7, 3)]);
        let out = fight.cast(1, &g, 10, c1, &table, &known);
        let take = FightAction::State { caster: 1, target: MONSTER, state: 6, on: false };
        // the 951 is the third cast of the turn, so its packet has sequence 3
        assert!(out.contains(&game(Some(3), take)), "{out:?}");
        // the game takes every 950 buff of the target off, so the buff of state 7 goes too, and its state stays
        assert_eq!(monster_states(&fight), (vec![(7, 3)], false));
        for _ in 0..5 {
            assert!(fight.end_turn_buffs(MONSTER).is_empty());
        }
        assert_eq!(monster_states(&fight), (vec![(7, 3)], false));
    }

    #[test]
    fn effect_951_on_a_fighter_without_the_state_sends_nothing() {
        let table = SpellTable::parse("10:1:2:1:1:0:951,0,0,6,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 10, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        assert!(fight
            .cast(1, &g, 10, c1, &table, &known)
            .iter()
            .all(|m| !matches!(m, ServerMessage::GameAction { kind: 950, .. })));
        assert_eq!(monster_states(&fight), (vec![], false));
    }

    #[test]
    fn a_state_of_effect_950_from_spell_139_skips_the_foes_of_the_caster() {
        let table = SpellTable::parse("139:1:2:1:1:0:950,0,0,6,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 139, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 139, c1, &table, &known);
        assert!(out.iter().all(|m| !matches!(m, ServerMessage::GameAction { kind: 950, .. })), "{out:?}");
        assert_eq!(monster_states(&fight), (vec![], false));
    }

    #[test]
    fn a_cast_that_needs_a_state_the_caster_lacks_is_refused_and_costs_nothing() {
        let table =
            SpellTable::parse("9:1:2:1:1:0:99,10,10\n").unwrap().with_targets("9:1:-:-:0:0:0:0:0:0:6:-\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 40);
        let ap = fight.fighters[0].ap;
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert_eq!(out, vec![ServerMessage::ActionRefused]);
        assert_eq!((fight.fighters[0].ap, life_of(&fight, MONSTER)), (ap, 40));
        // with the state the same cast goes through
        fight.fighters[0].states.insert(6, 2);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300, .. })), "{out:?}");
        assert_eq!(fight.fighters[0].ap, ap - 2);
    }

    #[test]
    fn a_cast_that_a_state_forbids_is_refused_and_the_same_cast_goes_without_it() {
        let table =
            SpellTable::parse("9:1:2:1:1:0:99,10,10\n").unwrap().with_targets("9:1:-:-:0:0:0:0:0:0:-:8\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].states.insert(8, -1);
        assert_eq!(fight.cast(1, &g, 9, c1, &table, &known), vec![ServerMessage::ActionRefused]);
        assert_eq!(fight.fighters[0].ap, 6, "a refused cast takes no AP");
    }

    #[test]
    fn an_invisibility_on_a_hidden_target_sends_nothing_and_adds_no_buff() {
        let table = SpellTable::parse("9:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 9, c1, &table, &known);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 150, .. })), "{out:?}");
        let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert_eq!(m.buffs.iter().filter(|b| b.effect == 150).count(), 1, "one buff only");
    }

    #[test]
    fn an_invisibility_line_with_zero_turns_puts_nothing() {
        let table = SpellTable::parse("9:1:2:1:1:0:150,0,0,0,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 150, .. })), "{out:?}");
        assert!(!hidden(&fight, MONSTER));
    }

    #[test]
    fn a_carried_fighter_gets_no_invisibility_and_the_carrier_still_does() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }];
        let (g, mut fight) = started();
        set_cell(&mut fight, MONSTER, next_to(&g, 200));
        link_carry(&mut fight, MONSTER, 1);
        let out = fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300, .. })), "{out:?}");
        assert!(!has_invisible(&out, 1, 1, 2), "{out:?}");
        assert!(!hidden(&fight, 1));

        let (g, mut fight) = started();
        set_cell(&mut fight, MONSTER, next_to(&g, 200));
        link_carry(&mut fight, 1, MONSTER);
        let out = fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        assert!(has_invisible(&out, 1, 1, 2), "{out:?}");
        assert!(hidden(&fight, 1));
    }

    #[test]
    fn the_self_invisibility_spells_hide_the_caster_for_three_turns_without_a_target() {
        for spell in [525, 546, 547, 548] {
            let table = SpellTable::parse(&format!("{spell}:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n")).unwrap();
            let known = [Starting { spell, level: 1, place: 1 }];
            let (g, mut fight) = started();
            let c1 = next_to(&g, 200);
            let out = fight.cast(1, &g, spell, c1, &table, &known);
            assert!(has_invisible(&out, 1, 1, 2), "spell {spell}: {out:?}");
            assert!(hidden(&fight, 1), "spell {spell}");
            let me = fight.fighters.iter().find(|f| f.id == 1).unwrap();
            // the caster's own buff gets the count's extra turn, as the other buffs of the caster do (spec 43 group 4)
            assert!(
                me.buffs.iter().any(|b| b.effect == 150 && b.turns == SELF_INVISIBILITY_TURNS + 1),
                "spell {spell}"
            );
        }
    }

    #[test]
    fn a_hidden_caster_shows_only_its_cell_to_everyone_with_a_common_spell_and_stays_hidden() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n9:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }, Starting { spell: 9, level: 1, place: 2 }];
        let (g, mut fight) = started();
        fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(out.contains(&ServerMessage::FighterPointed { fighter: 1, cell: 200 }), "{out:?}");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::FightCells(_))), "no real cell: {out:?}");
        assert!(hidden(&fight, 1), "still hidden");
    }

    #[test]
    fn a_hidden_caster_that_strikes_with_the_melee_blow_shows_itself_with_its_real_cell() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n0:1:2:1:1:0:150,0,0,0,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }, Starting { spell: 0, level: 1, place: 2 }];
        let (g, mut fight) = started();
        fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        let out = fight.cast(1, &g, 0, next_to(&g, 200), &table, &known);
        assert!(has_invisible(&out, 1, 1, 0), "{out:?}");
        assert!(out.contains(&ServerMessage::FightCells(vec![(1, CellId(200))])), "{out:?}");
        assert!(!hidden(&fight, 1));
    }

    #[test]
    fn an_instant_damage_of_a_hidden_caster_shows_it_before_the_hit() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n9:1:2:1:1:0:96,4,4,0,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }, Starting { spell: 9, level: 1, place: 2 }];
        let (g, mut fight) = started();
        fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        let reveal = out.iter().position(|m| matches_invisible(m, 1, 1, 0)).expect("the reveal");
        let hit =
            out.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: 100, .. })).expect("the damage");
        assert!(reveal < hit, "{out:?}");
        assert!(!hidden(&fight, 1));
    }

    #[test]
    fn a_damage_spell_that_does_not_reveal_keeps_the_caster_hidden() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n66:1:2:1:1:0:96,4,4,0,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }, Starting { spell: 66, level: 1, place: 2 }];
        let (g, mut fight) = started();
        fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 66, c1, &table, &known);
        assert!(!has_invisible(&out, 1, 1, 0), "{out:?}");
        assert!(hidden(&fight, 1));
    }

    #[test]
    fn a_damage_over_time_does_not_show_a_hidden_caster() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n9:1:2:1:1:0:96,4,4,0,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }, Starting { spell: 9, level: 1, place: 2 }];
        let (g, mut fight) = started();
        fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(!has_invisible(&out, 1, 1, 0), "{out:?}");
        assert!(hidden(&fight, 1));
    }

    #[test]
    fn an_unbewitch_shows_a_hidden_target_before_it_acts() {
        let table = SpellTable::parse("9:1:2:1:1:0:132,0,0,0,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.add_buff(MONSTER, 1, 150, 0, 3, 9);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        let reveal = out.iter().position(|m| matches_invisible(m, MONSTER, MONSTER, 0)).expect("the reveal");
        let unbewitch =
            out.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: 132, .. })).expect("the unbewitch");
        assert!(reveal < unbewitch, "{out:?}");
        assert!(!hidden(&fight, MONSTER));
    }

    #[test]
    fn the_fight_list_of_states_shows_no_cell_for_a_hidden_fighter() {
        let (_, mut fight) = started();
        fight.add_buff(MONSTER, 1, 150, 0, 3, 9);
        let ServerMessage::FighterStates(states) = fight.states() else { panic!("the states packet") };
        let cell_of = |id: i64| {
            states.iter().find_map(|s| match s {
                FighterTurnState::Alive { id: i, cell, .. } if *i == id => Some(*cell),
                _ => None,
            })
        };
        assert_eq!(cell_of(MONSTER), Some(None), "the hidden monster has no cell");
        assert_eq!(cell_of(1), Some(Some(CellId(200))), "the character has its cell");
    }
}
