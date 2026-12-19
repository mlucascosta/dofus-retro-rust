//! Clocks of the fight: placement, turn and away clocks, and the reconnection of a character.

use super::*;

impl Fight {
    /// The states of every fighter, for a character that comes into a fight already started (spec 47 §12): the monsters'
    /// team first, then the characters', and for each state a `GA7;950` with `,1` naming the fighter as caster and
    /// target. Empty when no fighter has a state. Not sent yet: the server refuses a join into a started fight.
    pub fn resent_states(&self) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        for team in [1u8, 0] {
            for f in self.fighters.iter().filter(|f| f.team == team) {
                for &state in f.states.keys() {
                    out.push(game(Some(7), FightAction::State { caster: f.id, target: f.id, state, on: true }));
                }
            }
        }
        out
    }

    /// The buffs of the fighters for a character that comes back into the fight (spec 41 §8): the characters' first, then
    /// the monsters', each fighter's buffs in their order. A buff whose line the game sends again (788 with 125) is
    /// preceded by its `GIE108`, as at its application. A buff that lasts the whole fight is announced with 999 turns.
    pub fn resent_buffs(&self) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        for team in [0u8, 1] {
            for f in self.fighters.iter().filter(|f| f.team == team) {
                for b in &f.buffs {
                    if b.effect == REDUCTION_BUFF {
                        continue;
                    }
                    let line = b.on_hit.as_ref().or(b.over_time.as_ref());
                    if let Some(e) = line {
                        out.extend(gie_side_packet(b, f.id, b.spell, e).map(ServerMessage::FightBuff));
                    }
                    let reconnect = match b.effect {
                        149 => Some(FightAction::Morph {
                            caster: b.caster,
                            target: f.id,
                            figure: self.default_figure(f.id),
                            value: b.value,
                            turns: i64::from(b.turns),
                        }),
                        150 => {
                            Some(FightAction::Invisibility { actor: b.caster, target: f.id, turns: i64::from(b.turns) })
                        }
                        _ => None,
                    };
                    out.extend(reconnect.map(|a| game(None, a)));
                    out.push(ServerMessage::FightBuff(BuffPacket {
                        effect: b.effect as i32,
                        target: f.id,
                        fields: gie_fields(b, b.spell, line).to_vec(),
                        duration: if b.turns < 0 { 999 } else { i64::from(b.turns) },
                        spell: b.spell,
                    }));
                }
            }
        }
        out
    }

    /// The figure a fighter has without any look-change buff: a character's, or the monster's.
    pub(super) fn default_figure(&self, id: i64) -> i32 {
        self.hero_lines
            .get(&id)
            .map(|h| h.figure)
            .or_else(|| self.monster_looks.get(&id).map(|l| l.figure as i32))
            .unwrap_or(0)
    }

    /// `Gt<leader>|+<id>;<name>;<level>`: the character `hero` in the team of its leader, the first character of the
    /// fight (spec 41 §8 item 3). None when the fight has no line for it.
    fn team_packet(&self, hero: i64) -> Option<ServerMessage> {
        let line = self.hero_lines.get(&hero)?;
        let leader = *self.heroes.first()?;
        Some(ServerMessage::FightTeamMember { leader, id: hero, name: line.name.clone(), level: line.level })
    }

    /// The two porting states (carried 8, carrier 3) taken off the character during the placement, sent to every
    /// fighter when it comes back (spec 41 §8 item 3): `GA;950;<id>;<id>,<state>,0`.
    pub fn placement_states(&self, hero: i64) -> Vec<ServerMessage> {
        [8, 3]
            .into_iter()
            .map(|state| game(None, FightAction::State { caster: hero, target: hero, state, on: false }))
            .collect()
    }

    /// The packets of a character that comes back into this fight (spec 41 §8), after its map and before its sheet is
    /// placed by the caller. In the placement: the join, the fighters and the places. In a fight in progress: the join
    /// (state 3), the fighters, the start, the order of the turns, the turn of the fighter who plays, the states and the
    /// buffs. The character is no longer away: its count is taken off.
    pub fn rejoin(&mut self, hero: i64, now_ms: u64) -> Vec<ServerMessage> {
        self.away.remove(&hero);
        if self.away_since.is_some_and(|(id, _)| id == hero) {
            self.away_since = None;
        }
        if !self.started {
            let mut out = vec![self.join()];
            out.extend(self.team_packet(hero));
            out.extend([self.gm_packet(), self.places_of(hero)]);
            out.extend(self.placement_states(hero));
            return out;
        }
        const ACTIVE: i32 = 3;
        let mut out = vec![ServerMessage::FightJoined(FightJoin {
            state: ACTIVE,
            cancel_button: false,
            duel: self.pvp.is_some(),
            spectator: false,
            time_ms: 0,
            kind: self.kind(),
        })];
        out.extend(self.team_packet(hero));
        out.extend([self.gm_packet(), ServerMessage::FightStarted, ServerMessage::TurnOrder(self.order.clone())]);
        if let Some(&id) = self.order.get(self.current) {
            out.push(ServerMessage::TurnStarted { id, time_ms: self.turn_time_left(now_ms) });
        }
        out.extend(self.resent_states());
        out.extend(self.resent_buffs());
        out
    }

    /// The player of the character `hero` is away (spec 41 §7): the character stays in the fight with its count at 20
    /// turns, and the others hear `Im1182` with its name and the count. When it is its turn, the turn passes at once, as
    /// the game does. Nothing for a character outside the fight, one already away, or a finished fight. From the sixth
    /// disconnection in the same fight on, the character leaves the fight instead (spec 41 §12), once it has started.
    pub fn disconnect(&mut self, hero: i64, name: &str, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        if self.outcome().is_some() || !self.heroes.contains(&hero) || self.away.contains_key(&hero) {
            return Vec::new();
        }
        let marks = self.disconnections.get(&hero).copied().unwrap_or(0);
        if self.started && marks >= ABANDON_AFTER {
            return self.leave(hero, grid, table);
        }
        self.disconnections.insert(hero, marks + 1);
        self.away.insert(hero, Away { turns: AWAY_TURNS, name: name.to_owned() });
        let mut out = vec![info("1182", format!("{name}~{AWAY_TURNS}"))];
        out.extend(self.pass(hero, grid, table));
        out
    }

    /// The character `hero` leaves the fight dead (spec 41 §11 and §12): its life goes to zero, its summons die with it,
    /// and its count is taken off. When it was its turn, the turn passes; otherwise the others get the states, where the
    /// death shows. It is no longer in the fight for a reconnection (see [`Fight::has_left`]).
    pub fn leave(&mut self, hero: i64, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        if !self.heroes.contains(&hero) || self.left.contains(&hero) {
            return Vec::new();
        }
        let was_its_turn = self.is_my_turn(hero);
        self.away.remove(&hero);
        if self.away_since.is_some_and(|(id, _)| id == hero) {
            self.away_since = None;
        }
        self.left.insert(hero);
        if let Some(f) = self.fighter_mut(hero) {
            f.life = 0;
        }
        self.note_death(hero);
        self.kill_summons(hero);
        if was_its_turn {
            return self.pass(hero, grid, table);
        }
        vec![self.states()]
    }

    /// The away fighter whose count is at zero leaves the fight (spec 41 §11): the fighter whose turn it is.
    pub fn leave_away(&mut self, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        match self.order.get(self.current).copied() {
            Some(hero) => self.leave(hero, grid, table),
            None => Vec::new(),
        }
    }

    /// True when the character `hero` left this fight dead (see [`Fight::leave`]).
    pub fn has_left(&self, hero: i64) -> bool {
        self.left.contains(&hero)
    }

    /// The clock of the fight at `now_ms` (spec 41 §7). The turn of an away fighter that the clock sees start counts one
    /// off, and `Im0162` tells what is left. When the count reaches zero, the fighter leaves the fight (`gone`, spec 41
    /// §11), with no message. Its turn passes by itself once `TURN_LIMIT_MS` has gone by (`due`), and the caller then
    /// calls [`Fight::pass_away`].
    pub fn away_clock(&mut self, now_ms: u64) -> AwayTick {
        let live = self.started && self.outcome().is_none();
        let away_turn =
            if live { self.order.get(self.current).copied().filter(|id| self.away.contains_key(id)) } else { None };
        let Some(id) = away_turn else {
            self.away_since = None;
            return AwayTick::default();
        };
        if let Some((since_id, since)) = self.away_since {
            if since_id == id {
                return AwayTick { due: now_ms.saturating_sub(since) >= TURN_LIMIT_MS, ..AwayTick::default() };
            }
        }
        self.away_since = Some((id, now_ms));
        let Some(away) = self.away.get_mut(&id) else {
            return AwayTick::default();
        };
        away.turns = (away.turns - 1).max(0);
        if away.turns == 0 {
            return AwayTick { gone: true, ..AwayTick::default() };
        }
        AwayTick { messages: vec![info("0162", format!("{}~{}", away.name, away.turns))], ..AwayTick::default() }
    }

    /// Passes the turn of the away fighter whose time is up (see [`Fight::away_clock`]), and plays the turns after it.
    pub fn pass_away(&mut self, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        let Some(id) = self.order.get(self.current).copied() else {
            return Vec::new();
        };
        self.away_since = None;
        self.pass(id, grid, table)
    }

    /// The turn order is drawn again when the fight starts, by initiative with the teams alternating, as the game does
    /// (spec 41 §38); the characters carry the initiative of their sheet (stat 174), the monsters that of their grade.
    pub fn with_initiative_order(mut self, on: bool) -> Fight {
        self.by_initiative = on;
        self
    }

    /// When the order puts a monster first, plays its turn and the ones after it up to the next character, right after
    /// the start (the grid and the spells come from the caller). Nothing otherwise.
    pub fn play_opening(&mut self, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        if !std::mem::take(&mut self.opening_pending) || self.outcome().is_some() {
            return out;
        }
        let Some(&id) = self.order.get(self.current) else { return out };
        self.monster_turn(grid, table, id, &mut out);
        if self.outcome().is_none() {
            out.extend(self.poison_from_ap(id));
            out.extend(self.glyphs_at_turn_end(grid, id));
            out.extend(self.end_turn_buffs_on(id, Some(grid)));
            out.push(ServerMessage::TurnFinished(id));
            self.next_turn(grid, table, &mut out);
        }
        out
    }

    /// Draws the order of the fighters alive now, by [`alternating_order`].
    pub(super) fn draw_order(&mut self) {
        let of = |f: &Fighter| {
            let initiative = match self.monster_initiative.get(&f.id) {
                Some(&i) if !self.heroes.contains(&f.id) => i,
                _ => self.total_stats(f.id).effect(crate::items::effect::INITIATIVE),
            };
            (f.id, initiative)
        };
        let team = |t: u8| -> Vec<(i64, i64)> {
            self.order
                .iter()
                .filter_map(|id| self.fighters.iter().find(|f| f.id == *id && f.team == t))
                .map(of)
                .collect()
        };
        self.order = super::alternating_order(&team(0), &team(1));
        self.current = 0;
    }

    /// Notes when the placement began, at `now_ms` (spec 41 §19): the fight was just created.
    pub fn start_placement(&mut self, now_ms: u64) {
        self.placement_since = Some(now_ms);
    }

    /// True when the placement time is up at `now_ms` and the fight has not started (spec 41 §19).
    pub fn placement_over(&self, now_ms: u64) -> bool {
        // a duel has no placement time: it starts when both are ready (spec 41 §29)
        self.pvp != Some(crate::pvp::PvpKind::Challenge)
            && !self.started
            && self.placement_since.is_some_and(|since| now_ms.saturating_sub(since) >= PLACEMENT_MS as u64)
    }

    /// True when the second placement window of a fight against a collector is over at `now_ms`; false before the
    /// defenders were called and once the fight started.
    pub fn defenders_window_over(&self, now_ms: u64) -> bool {
        !self.started
            && self.defenders_window_since.is_some_and(|since| now_ms.saturating_sub(since) >= DEFENDERS_WINDOW_MS)
    }

    /// The fight starts by itself when its placement time is up (spec 41 §19); nothing once it has started.
    pub fn start_on_time(&mut self) -> Vec<ServerMessage> {
        if self.started {
            return Vec::new();
        }
        self.start_messages()
    }

    /// Notes at `now_ms` the start of the turn of the fighter who plays, when the clock has not seen it yet (spec 41 §18).
    /// Nothing before the fight starts or after it ends.
    pub fn mark_clock(&mut self, now_ms: u64) {
        if !self.started || self.outcome().is_some() {
            self.turn_since = None;
            return;
        }
        if self.started_at.is_none() {
            self.started_at = Some(now_ms);
        }
        let Some(&id) = self.order.get(self.current) else {
            return;
        };
        if !matches!(self.turn_since, Some((marked, _)) if marked == id) {
            self.turn_since = Some((id, now_ms));
        }
    }

    /// The fighter who plays has had its turn time, and the limit of the turn is up at `now_ms` (spec 41 §18): its turn
    /// passes by itself (see [`Fight::pass_on_time`]).
    pub fn turn_over(&self, now_ms: u64) -> bool {
        self.turn_running(now_ms).is_some_and(|elapsed| elapsed >= TURN_LIMIT_MS)
            && self.turn_since.is_some_and(|(id, _)| !self.away.contains_key(&id))
    }

    /// The time the turn of the fighter who plays has left at `now_ms`, in milliseconds (spec 41 §18, item 4); the full
    /// turn time when the clock has not marked the turn yet.
    pub fn turn_time_left(&self, now_ms: u64) -> i64 {
        match self.turn_running(now_ms) {
            Some(elapsed) => (TURN_MS - elapsed.min(TURN_MS as u64) as i64).max(0),
            None => TURN_MS,
        }
    }

    /// True when the turn of `hero` has run its turn time at `now_ms`: its action then ends the turn in place of the
    /// action (spec 41 §18, item 3).
    pub fn turn_expired(&self, hero: i64, now_ms: u64) -> bool {
        self.is_my_turn(hero) && self.turn_running(now_ms).is_some_and(|elapsed| elapsed >= TURN_MS as u64)
    }

    /// Milliseconds since the turn of the fighter who plays began, when the clock marked it (spec 41 §18).
    pub(super) fn turn_running(&self, now_ms: u64) -> Option<u64> {
        let (marked, since) = self.turn_since?;
        (self.started && self.outcome().is_none() && self.order.get(self.current) == Some(&marked))
            .then(|| now_ms.saturating_sub(since))
    }

    /// Passes the turn of the fighter who plays because its time is up (see [`Fight::turn_over`]); the others play as
    /// after any pass.
    pub fn pass_on_time(&mut self, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        match self.order.get(self.current).copied() {
            Some(id) => self.pass(id, grid, table),
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::test_support::*;

    #[test]
    fn the_list_shows_the_real_start_and_not_the_placement() {
        let mut fight = Fight::new(&grid(), 1, 200, 150, hero(), &members(), &cells()).unwrap();
        fight.start_placement(1_000);
        fight.set_ready(1, true);
        assert_eq!(fight.listing(1, |_| 0).started, Some(1_000), "before the clock sees it, the placement time");
        fight.mark_clock(61_000);
        assert_eq!(fight.listing(1, |_| 0).started, Some(61_000));
        fight.mark_clock(70_000);
        assert_eq!(fight.listing(1, |_| 0).started, Some(61_000), "noted once");
    }

    #[test]
    fn the_turn_of_a_connected_character_passes_by_itself_after_the_turn_time_and_two_seconds() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        assert_eq!(fight.order[fight.current], 1);
        let t0 = 1_000_000;
        fight.mark_clock(t0);
        assert!(!fight.turn_over(t0 + 31_999), "not yet");
        assert!(fight.turn_over(t0 + 32_000), "its time is up");
        let out = fight.pass_on_time(&g, &table);
        assert!(out.contains(&ServerMessage::TurnFinished(1)), "{out:?}");
        assert!(out.contains(&ServerMessage::TurnStarted { id: 2, time_ms: TURN_MS }), "{out:?}");
        assert_eq!(fight.order[fight.current], 2);
    }

    #[test]
    fn the_time_left_of_a_turn_counts_down_from_the_mark_and_goes_to_the_reconnection() {
        let (_g, mut fight) = started_two();
        let t0 = 1_000_000;
        fight.mark_clock(t0);
        assert_eq!(fight.turn_time_left(t0), TURN_MS);
        assert_eq!(fight.turn_time_left(t0 + 10_000), 20_000);
        assert_eq!(fight.turn_time_left(t0 + 40_000), 0, "never below zero");
        let packets = fight.rejoin(2, t0 + 10_000);
        assert!(packets.contains(&ServerMessage::TurnStarted { id: 1, time_ms: 20_000 }), "{packets:?}");
    }

    #[test]
    fn an_action_after_the_turn_time_ends_the_turn_in_place_of_the_action() {
        let (_g, mut fight) = started_two();
        let t0 = 1_000_000;
        fight.mark_clock(t0);
        assert!(!fight.turn_expired(1, t0 + 29_999));
        assert!(fight.turn_expired(1, t0 + 30_000));
        assert!(!fight.turn_expired(2, t0 + 30_000), "not its turn");
    }

    #[test]
    fn the_placement_starts_the_fight_by_itself_when_its_time_is_up() {
        let g = grid();
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
        let t0 = 1_000_000;
        fight.start_placement(t0);
        assert!(!fight.placement_over(t0 + 44_999), "not yet");
        assert!(fight.placement_over(t0 + 45_000), "its time is up");
        let started = fight.start_on_time();
        assert!(started.contains(&ServerMessage::FightStarted), "{started:?}");
        assert!(started.contains(&ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS }), "{started:?}");
        assert!(fight.started);
        assert!(!fight.placement_over(t0 + 60_000), "a started fight has no placement time");
        assert!(fight.start_on_time().is_empty());
    }

    #[test]
    fn a_fight_started_by_its_ready_characters_is_not_started_by_the_placement_clock() {
        let g = grid();
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
        assert!(fight.join_hero(2, hero()).is_some());
        let t0 = 1_000_000;
        fight.start_placement(t0);
        fight.set_ready(1, true);
        fight.set_ready(2, true);
        assert!(!fight.placement_over(t0 + 60_000));
        assert!(fight.start_on_time().is_empty());
    }

    #[test]
    fn a_disconnected_character_whose_turn_it_is_passes_it_and_the_fight_is_told() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        let out = fight.disconnect(1, "Alfa", &g, &table);
        assert_eq!(out[0], info_of("1182", "Alfa~20"));
        assert!(out.contains(&ServerMessage::TurnFinished(1)), "{out:?}");
        assert!(out.contains(&ServerMessage::TurnStarted { id: 2, time_ms: TURN_MS }), "{out:?}");
        assert_eq!(fight.away.get(&1).map(|a| a.turns), Some(20));
        // a second mark of the same character says nothing
        assert!(fight.disconnect(1, "Alfa", &g, &table).is_empty());
    }

    #[test]
    fn the_turn_of_an_away_character_counts_down_and_passes_after_the_turn_time_and_two_seconds() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        fight.disconnect(2, "Beta", &g, &table);
        // the first character passes: the monsters play and the turn comes back to the away one
        fight.pass(1, &g, &table);
        assert_eq!(fight.order[fight.current], 2);
        let t0 = 1_000_000;
        let tick = fight.away_clock(t0);
        assert_eq!((tick.messages, tick.due), (vec![info_of("0162", "Beta~19")], false));
        let tick = fight.away_clock(t0 + 31_999);
        assert_eq!((tick.messages, tick.due), (Vec::new(), false), "not yet");
        let tick = fight.away_clock(t0 + 32_000);
        assert_eq!((tick.messages, tick.due), (Vec::new(), true), "its time is up");
        let out = fight.pass_away(&g, &table);
        assert!(out.contains(&ServerMessage::TurnFinished(2)), "{out:?}");
        assert!(out.contains(&ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS }), "{out:?}");
        let tick = fight.away_clock(t0 + 40_000);
        assert_eq!((tick.messages, tick.due), (Vec::new(), false), "the first character plays: nothing is counted");
    }

    #[test]
    fn the_count_of_an_away_character_reaches_zero_on_the_twentieth_turn_and_then_it_leaves_dead() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        fight.disconnect(2, "Beta", &g, &table);
        fight.pass(1, &g, &table);
        let mut t = 1_000_000;
        // one start of its turn per round: the count goes 19, 18, ..., 1 with a message, then 0 with the removal
        for left in (0..20).rev() {
            let tick = fight.away_clock(t);
            if left == 0 {
                assert!(tick.gone, "the count is at zero: it leaves the fight");
                assert!(tick.messages.is_empty(), "no count message at zero");
                let out = fight.leave_away(&g, &table);
                assert!(!fight.is_alive(2), "it is dead");
                assert!(fight.has_left(2) && !fight.away.contains_key(&2), "it is out of the fight");
                assert!(out.contains(&ServerMessage::TurnFinished(2)), "its turn passed: {out:?}");
                assert!(out.contains(&ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS }), "{out:?}");
                assert!(fight.outcome().is_none(), "the fight goes on: the first character and the monsters live");
                return;
            }
            assert!(!tick.gone);
            assert_eq!(tick.messages, vec![info_of("0162", &format!("Beta~{left}"))]);
            t += 32_000;
            assert!(fight.away_clock(t).due, "its time is up");
            fight.pass_away(&g, &table);
            fight.pass(1, &g, &table);
            t += 1_000;
        }
        panic!("the count never reached zero");
    }

    #[test]
    fn the_sixth_disconnection_in_the_same_fight_makes_the_character_leave_and_the_fifth_only_marks() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        for _ in 0..4 {
            fight.disconnect(2, "Beta", &g, &table);
            fight.rejoin(2, 0);
        }
        // the fifth mark is an ordinary one: the count of 20 and the message
        let fifth = fight.disconnect(2, "Beta", &g, &table);
        assert_eq!(fifth[0], info_of("1182", "Beta~20"), "{fifth:?}");
        assert!(fight.away.contains_key(&2) && !fight.has_left(2));
        fight.rejoin(2, 0);
        // the sixth one: no message about the count, the character is dead and out
        let sixth = fight.disconnect(2, "Beta", &g, &table);
        assert!(!sixth.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "1182")), "{sixth:?}");
        assert!(fight.has_left(2) && !fight.is_alive(2) && !fight.away.contains_key(&2));
        assert!(sixth.contains(&fight.states()), "the others get the death in the states");
        assert!(fight.outcome().is_none(), "the first character lives");
    }
}
