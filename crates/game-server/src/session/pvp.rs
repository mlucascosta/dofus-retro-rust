//! Duels and attacks between characters on the connection (spec 41 §29): `GA900` asks a duel, `GA901` accepts it, `GA902`
//! refuses or cancels it, and `GA906` attacks a character of another side. The fight that follows is the one of
//! `Fight::between_players`; the character asked or attacked gets its packets through the presence and takes the fight
//! up at its next line (see `Session::handle`).

use super::*;
use crate::pvp::{self, Asked, PvpKind};

/// The super area where a duel asked of a dishonored character becomes an attack (the game's rule).
const DUEL_AGGRESSION_SUPER_AREA: u32 = 3;

impl Session {
    /// True when the character cannot take a duel or an attack now: in a fight, in a dialog, a shop, the bank, a craft, the
    /// stable, a collection or an open trade.
    fn pvp_busy(&self, world: &World) -> bool {
        self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || self.stable
            || self.collecting.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn))
    }

    /// Whether `id` is alive (not dead by energy).
    fn pvp_alive(world: &World, id: CharacterId) -> bool {
        world.characters.get(id).is_some_and(|c| c.energy != energy::DEAD)
    }

    /// `GA900<id>`: the character asks `target` for a duel. Both are told to the map (`GA;900`); a busy asker hears
    /// `GA;903;<asker>;o` and a busy asked `GA;903;<asker>;z`, as the game does.
    pub(super) fn ask_duel(&mut self, target: i64, world: &mut World) -> Reply {
        let (Some(me), Some((map, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        if target == me.0 || world.presence.moderation.blocked(Block::Fights) {
            return Reply::default(); // `BLOCKFIGHT` takes the asking in silence
        }
        if world.quest_books.super_area_of(map) == Some(DUEL_AGGRESSION_SUPER_AREA)
            && world.characters.get(CharacterId(target)).is_some_and(|c| c.standing.dishonor > 0)
        {
            return self.aggress_by_duel(target, world);
        }
        let refused = |why| Reply { messages: vec![pvp::duel_refused(me.0, why)], close: false };
        if !Self::pvp_alive(world, me) || self.pvp_busy(world) || world.presence.duels.busy(me.0) {
            return refused('o');
        }
        let Some(conn) = world.presence.find_on_map(map, CharacterId(target)) else {
            return refused('z');
        };
        if !Self::pvp_alive(world, CharacterId(target))
            || world.fights.find_by_hero(target).is_some()
            || world.presence.trades.busy(conn)
        {
            return refused('z');
        }
        match world.presence.duels.ask(me.0, target) {
            Asked::Started => {}
            Asked::AskerBusy => return refused('o'),
            Asked::TargetBusy => return refused('z'),
        }
        let asked = pvp::duel_asked(me.0, target);
        world.presence.send_to_map(map, self.link, asked.clone());
        Reply { messages: vec![asked], close: false }
    }

    /// A duel asked of a dishonored character in a super area where the game turns it into an attack: the fight of an
    /// aggression starts at once, with no answer to wait for, and with no dishonor or wings for the asker. It starts only
    /// when the asker is alive and free, and the target is on the map, free, alive, of another side, and neither is a
    /// ghost; otherwise nothing happens.
    fn aggress_by_duel(&mut self, target: i64, world: &mut World) -> Reply {
        let (Some(me), Some((map, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        let victim = CharacterId(target);
        let free =
            |id: CharacterId| Self::pvp_alive(world, id) && world.characters.get(id).is_some_and(|c| c.energy != 0);
        if !free(me) || self.pvp_busy(world) || !free(victim) {
            return Reply::default();
        }
        let Some(conn) = world.presence.find_on_map(map, victim) else {
            return Reply::default();
        };
        if world.fights.find_by_hero(target).is_some() || world.presence.trades.busy(conn) {
            return Reply::default();
        }
        let sides =
            (world.characters.get(me).map(|c| c.standing.side), world.characters.get(victim).map(|c| c.standing.side));
        if !matches!(sides, (Some(mine), Some(theirs)) if pvp::may_aggress(mine, theirs)) {
            return Reply::default();
        }
        let started = pvp::aggression_started(me.0, target);
        world.presence.send_to_map(map, self.link, started.clone());
        self.start_pvp(PvpKind::Aggression, me.0, target, vec![started], world)
    }

    /// `GA901<id>`: the character accepts the duel `from` asked of it. The map hears `GA;901` and the fight starts at once:
    /// `from` is team 0.
    pub(super) fn accept_duel(&mut self, from: i64, world: &mut World) -> Reply {
        let (Some(me), Some((map, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        if world.presence.moderation.blocked(Block::Fights)
            || !Self::pvp_alive(world, me)
            || self.fight.is_some()
            || !world.presence.duels.accept(me.0, from)
        {
            return Reply::default();
        }
        let accepted = pvp::duel_accepted(from, me.0);
        world.presence.send_to_map(map, self.link, accepted.clone());
        self.start_pvp(PvpKind::Challenge, from, me.0, vec![accepted], world)
    }

    /// `GA902`: the character refuses the duel asked of it, or cancels the one it asked. The map hears `GA;902`.
    pub(super) fn cancel_duel(&mut self, world: &mut World) -> Reply {
        let (Some(me), Some((map, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        let Some(other) = world.presence.duels.cancel(me.0) else {
            return Reply::default();
        };
        let cancelled = pvp::duel_cancelled(other, me.0);
        world.presence.send_to_map(map, self.link, cancelled.clone());
        Reply { messages: vec![cancelled], close: false }
    }

    /// `GA906<id>`: the character attacks `target`, of another side. A neutral target dishonors the attacker (`Im084;1`) and
    /// the attacker's wings come out; the map hears `GA;906` and the fight starts at once (the attacker is team 0). Nothing
    /// when the target is on another map, in a fight or dead, or of the same side as the attacker.
    pub(super) fn aggress(&mut self, target: i64, world: &mut World) -> Reply {
        let (Some(me), Some((map, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        let victim = CharacterId(target);
        if target == me.0 || !Self::pvp_alive(world, me) || self.pvp_busy(world) {
            return Reply::default();
        }
        let Some(conn) = world.presence.find_on_map(map, victim) else {
            return Reply::default();
        };
        if !Self::pvp_alive(world, victim)
            || world.fights.find_by_hero(target).is_some()
            || world.presence.trades.busy(conn)
        {
            return Reply::default();
        }
        let (Some(mine), Some(theirs)) =
            (world.characters.get(me).map(|c| c.standing), world.characters.get(victim).map(|c| c.standing))
        else {
            return Reply::default();
        };
        if !pvp::may_aggress(mine.side, theirs.side) {
            return Reply::default();
        }
        let mut messages = Vec::new();
        let mut shown = false;
        if let Some(c) = world.characters.get_mut(me) {
            if pvp::dishonors(theirs.side) {
                c.standing.add_dishonor(1);
                messages.push(super::dialog::im_message("084", Some("1".to_owned())));
                shown = true;
            }
            if c.standing.is_aligned() && !c.standing.wings {
                c.standing.wings = true;
                shown = true;
            }
        }
        if shown {
            messages.extend(self.standing_shown(me, world));
        }
        let started = pvp::aggression_started(me.0, target);
        world.presence.send_to_map(map, self.link, started.clone());
        messages.push(started);
        self.start_pvp(PvpKind::Aggression, me.0, target, messages, world)
    }

    /// Starts the fight of `first` (team 0) against `second` on the map of this session, one of the two being its character:
    /// both leave the map and get the join, the placement cells and the fighters' cells. `preface` goes first in the answer.
    /// Nothing when a character has no sheet or place, or the map has no placement cell left.
    fn start_pvp(
        &mut self,
        kind: PvpKind,
        first: i64,
        second: i64,
        mut preface: Vec<ServerMessage>,
        world: &mut World,
    ) -> Reply {
        let (Some(me), Some((map, my_cell)), Some(grid)) = (self.selected, self.place, self.grid.as_ref()) else {
            return Reply { messages: preface, close: false };
        };
        let other = if me.0 == first { second } else { first };
        let cell_of = |id: i64| {
            if id == me.0 {
                Some(my_cell)
            } else {
                world.presence.cell_on_map(map, CharacterId(id))
            }
        };
        let (Some(first_cell), Some(second_cell)) = (cell_of(first), cell_of(second)) else {
            return Reply { messages: preface, close: false };
        };
        let Some(other_conn) = world.presence.find_on_map(map, CharacterId(other)) else {
            return Reply { messages: preface, close: false };
        };
        let blocked = |c: i32| {
            world.maps.exit(map, c).is_some()
                || world.npcs.on(map).iter().any(|a| a.cell().is_some_and(|x| i32::from(x.0) == c))
        };
        let candidates = fight::placement_cells(grid, blocked);
        recover_life(world, CharacterId(first));
        recover_life(world, CharacterId(second));
        let hero = |id: i64| {
            world.characters.get(CharacterId(id)).map(|c| hero_of(c, &worn_bonus(c, world.inventories, world.items)))
        };
        let (Some(first_hero), Some(second_hero)) = (hero(first), hero(second)) else {
            return Reply { messages: preface, close: false };
        };
        let Some(mut fight) = Fight::between_players(
            kind,
            grid,
            (first, first_cell, first_hero),
            (second, second_cell, second_hero),
            &candidates,
            world.fight_places_in_use(map).as_ref(),
        )
        .map(|f| f.with_summon_sheets(world.monsters.sheets())) else {
            return Reply { messages: preface, close: false };
        };
        fight.start_placement(world.clock_ms);
        fight.map = map;
        // a duel waiting for either character is over: they are in a fight now
        for id in [first, second] {
            if let Some(partner) = world.presence.duels.cancel(id) {
                world.presence.send_to_map(map, None, pvp::duel_cancelled(id, partner));
            }
        }
        let packets = |hero: i64| vec![fight.join(), fight.places_of(hero), fight.gm_packet(), fight.positions()];
        let (mine, theirs) = (packets(me.0), packets(other));
        let conn = self.link;
        if let Some(conn) = conn {
            world.presence.leave(conn);
        }
        world.presence.leave(other_conn);
        let fight_id = world.fights.create(fight);
        let look = |id: i64| match kind {
            PvpKind::Aggression => {
                format!("0;{}", world.characters.get(CharacterId(id)).map_or(0, |c| c.standing.side))
            }
            PvpKind::Challenge => "0;-1".to_owned(),
        };
        let (first_look, second_look) = (look(first), look(second));
        super::fight_watch::announce_flag(
            world,
            fight_id,
            0,
            super::fight_watch::side(first, first_cell, &first_look),
            super::fight_watch::side(second, second_cell, &second_look),
        );
        self.fight = Some(fight_id);
        if let Some(conn) = conn {
            world.presence.join_fight(conn, me.0);
        }
        world.presence.join_fight(other_conn, other);
        for message in theirs {
            world.presence.send_to_character(other, message);
        }
        preface.extend(mine);
        Reply { messages: preface, close: false }
    }

    /// The character of this session is in a fight another connection started for it (a duel it accepted from the other
    /// side, an attack on it): the fight is its own from now on.
    pub(super) fn take_up_fight(&mut self, world: &World) {
        let (Some(me), Some(conn), None) = (self.selected, self.link, self.fight) else {
            return;
        };
        if world.presence.fight_conn(me.0) != Some(conn) {
            return;
        }
        if let Some(id) = world.fights.find_by_hero(me.0) {
            self.fight = Some(id);
            self.pending = None;
            // a defender called to a collector's fight comes from another map: its place and grid are the fight's
            if let Some(fight) = world.fights.get(id).filter(|f| self.place.is_none_or(|(map, _)| map != f.map)) {
                self.place = Some((fight.map, fight.cell_of(me.0)));
                self.grid = world.maps.grid(fight.map);
            }
        }
    }
}

/// The honor rate of the server (the reference's `rateHonor`): one, as the game is played without a rate.
const HONOR_RATE: f64 = 1.0;

/// Settles the honor of an attack between sides that just ended (spec 41 §29): each character of the winning side gets the
/// honor of the reference formula and loses a point of dishonor, each of the losing side loses honor, all down to zero at
/// the least. Only when both who began the fight are of a side (a neutral target gives nothing). Returns, by character,
/// the columns of its entry of `GE` and its notices (the amount, the grade, then the new sheet). Empty for a duel or
/// a fight that has no winner.
pub(super) fn settle_honor(world: &mut World, fight: &Fight) -> HashMap<i64, (fight::HonorEnd, Vec<ServerMessage>)> {
    let mut out = HashMap::new();
    let prism = fight.prism.as_ref();
    if (fight.pvp != Some(PvpKind::Aggression) && prism.is_none()) || fight.outcome().is_none() {
        return out;
    }
    let standing = |world: &World, id: i64| world.characters.get(CharacterId(id)).map(|c| (c.level, c.standing));
    let team = |t: u8| fight.heroes.iter().copied().filter(move |&h| fight.team_of_hero(h) == t);
    // against a prism only the attackers began the fight: the prism's side has no character to ask
    let beginners_aligned = [0u8, 1]
        .iter()
        .filter(|&&t| prism.is_none() || t == 0)
        .all(|&t| team(t).next().and_then(|h| standing(world, h)).is_some_and(|(_, st)| st.is_aligned()));
    let combatant =
        |world: &World, id: i64| standing(world, id).map(|(level, st)| pvp::Combatant { level, grade: st.grade() });
    let side = |world: &World, t: u8| -> Vec<(i64, pvp::Combatant)> {
        team(t).filter_map(|h| combatant(world, h).map(|c| (h, c))).collect()
    };
    let winning = fight.outcome().unwrap_or(0);
    let winners = side(world, winning);
    let losers = side(world, 1 - winning);
    let mut all_winners: Vec<pvp::Combatant> = winners.iter().map(|(_, c)| *c).collect();
    let mut all_losers: Vec<pvp::Combatant> = losers.iter().map(|(_, c)| *c).collect();
    // the prism counts as a fighter of its team, by its level and grade
    if let Some(foe) = prism {
        let counted = pvp::Combatant { level: foe.level, grade: foe.grade };
        if winning == 1 {
            all_winners.push(counted);
        } else {
            all_losers.push(counted);
        }
    }
    // a prism alone on the losing side gives nothing to who took it
    let prism_alone = prism.is_some() && winning == 0 && losers.is_empty();
    for (&hero, wins) in winners.iter().map(|(h, _)| (h, true)).chain(losers.iter().map(|(h, _)| (h, false))) {
        let id = CharacterId(hero);
        let Some((_, before)) = standing(world, hero) else {
            continue;
        };
        let me = pvp::Combatant { level: 0, grade: before.grade() };
        let factor = HONOR_RATE * world.presence.conquest.factor(before.side, before.grade());
        let mut amount = if beginners_aligned && !prism_alone {
            pvp::honor_change(&all_winners, &all_losers, me, wins, factor)
        } else {
            0
        };
        // only an attack between sides gives a point of dishonor back
        let mut dishonor_won = if wins && beginners_aligned && before.dishonor > 0 && prism.is_none() { -1 } else { 0 };
        let mut notices = Vec::new();
        if before.is_aligned() {
            if let Some(c) = world.characters.get_mut(id) {
                // a loss never takes more than the honor held
                if i64::from(before.honor) + i64::from(amount) < 0 {
                    amount = -(before.honor as i32);
                }
                let change = if amount >= 0 {
                    c.standing.gain_honor(amount.unsigned_abs())
                } else {
                    c.standing.lose_honor(amount.unsigned_abs())
                };
                if dishonor_won < 0 {
                    c.standing.remove_dishonor(1);
                } else {
                    dishonor_won = 0;
                }
                if let Some(change) = change {
                    notices = super::alignment::honor_notices(change, amount >= 0);
                }
                notices.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
            }
        }
        let Some((_, after)) = standing(world, hero) else {
            continue;
        };
        let grade = after.grade();
        let (min, max) = if after.is_aligned() {
            let at = usize::from(grade).saturating_sub(1);
            (
                crate::alignment::GRADE_HONOR.get(at).copied().unwrap_or(0),
                crate::alignment::GRADE_HONOR.get(at + 1).copied().unwrap_or(crate::alignment::MAX_HONOR),
            )
        } else {
            (0, 0)
        };
        let columns = fight::HonorEnd {
            min,
            max,
            honor: after.honor,
            won: amount,
            grade,
            dishonor: after.dishonor,
            dishonor_won,
        };
        out.insert(hero, (columns, notices));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::Standing;
    use crate::session::test_support::*;
    use std::sync::mpsc::Receiver;

    /// Bow (1), Belle (2) and Chris (3) in the game on the synthetic map, each with a connection and a listener.
    fn trio() -> (Realm, [Session; 3], [Receiver<ServerMessage>; 3]) {
        let (mut realm, _, _) = walking();
        realm.characters =
            Characters::parse("conta:Bow:2:0:5:-1:-1:-1\nconta:Belle:2:0:5:-1:-1:-1\nconta:Chris:2:0:5:-1:-1:-1\n")
                .unwrap();
        let mut sessions = Vec::new();
        let mut rxs = Vec::new();
        for id in 1..=3 {
            let (tx, rx) = std::sync::mpsc::channel();
            realm.presence.open(id as u64, tx);
            let mut s = log_in_as(&mut realm, id as u64, id);
            realm.handle(&mut s, "GI");
            sessions.push(s);
            rxs.push(rx);
        }
        rxs.iter().for_each(|rx| while rx.try_recv().is_ok() {});
        let [a, b, c] = <[Session; 3]>::try_from(sessions).ok().unwrap();
        let [x, y, z] = <[Receiver<ServerMessage>; 3]>::try_from(rxs).ok().unwrap();
        (realm, [a, b, c], [x, y, z])
    }

    fn side(realm: &mut Realm, id: i64, side: u8, honor: u32) {
        let c = realm.characters.get_mut(CharacterId(id)).unwrap();
        c.standing = Standing { honor, ..Standing::joined(side) };
    }

    fn action(kind: i32, a: i64, b: i64) -> ServerMessage {
        ServerMessage::GameAction { action: None, kind, fields: vec![a.to_string(), b.to_string()] }
    }

    /// Bow asks Belle and she accepts: both in the placement of a duel, Bow's reply and Belle's.
    fn accepted() -> (Realm, [Session; 3], [Receiver<ServerMessage>; 3], Vec<ServerMessage>) {
        let (mut realm, mut s, rx) = trio();
        realm.handle(&mut s[0], "GA9002");
        let reply = realm.handle(&mut s[1], "GA9011").messages;
        (realm, s, rx, reply)
    }

    /// Both ready and every turn passed until `loser` has no life: the fight of `realm` ended through Bow's connection.
    fn play_out(realm: &mut Realm, s: &mut [Session; 3], loser: i64) -> Vec<ServerMessage> {
        realm.handle(&mut s[0], "GR1");
        realm.handle(&mut s[1], "GR1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        let fight = realm.fights.get_mut(id).unwrap();
        fight.fighters.iter_mut().find(|f| f.id == loser).unwrap().life = 0;
        // the character whose turn it is passes: the fight sees the end
        let turn = playing(realm, id);
        let at = if turn == 1 { 0 } else { 1 };
        realm.handle(&mut s[at], "Gt").messages
    }

    #[test]
    fn asking_a_duel_tells_the_map_and_the_asker() {
        let (mut realm, mut s, rx) = trio();
        let reply = realm.handle(&mut s[0], "GA9002").messages;
        assert_eq!(reply, vec![action(900, 1, 2)]);
        for listener in &rx[1..] {
            assert_eq!(heard(listener), vec![action(900, 1, 2)]);
        }
        assert!(realm.presence.duels.busy(1) && realm.presence.duels.busy(2));
    }

    #[test]
    fn a_busy_asker_or_a_busy_asked_is_refused_with_its_letter() {
        let (mut realm, mut s, _rx) = trio();
        realm.handle(&mut s[0], "GA9002");
        let asker = realm.handle(&mut s[0], "GA9003").messages;
        assert_eq!(asker, vec![crate::pvp::duel_refused(1, 'o')], "the asker waits for an answer");
        let asked = realm.handle(&mut s[2], "GA9002").messages;
        assert_eq!(asked, vec![crate::pvp::duel_refused(3, 'z')], "the asked has a duel waiting");
    }

    #[test]
    fn a_duel_asked_of_a_character_who_is_not_on_the_map_is_refused() {
        let (mut realm, mut s, _rx) = trio();
        let reply = realm.handle(&mut s[0], "GA90099").messages;
        assert_eq!(reply, vec![crate::pvp::duel_refused(1, 'z')]);
        assert!(!realm.presence.duels.busy(1));
    }

    #[test]
    fn the_asked_refuses_and_the_asker_cancels_with_the_map_hearing_both() {
        let (mut realm, mut s, rx) = trio();
        realm.handle(&mut s[0], "GA9002");
        heard(&rx[0]);
        let refused = realm.handle(&mut s[1], "GA9021").messages;
        assert_eq!(refused, vec![action(902, 1, 2)]);
        assert_eq!(heard(&rx[0]), vec![action(902, 1, 2)], "the asker hears it as the map");
        assert!(!realm.presence.duels.busy(1));
        realm.handle(&mut s[0], "GA9002");
        let cancelled = realm.handle(&mut s[0], "GA9022").messages;
        assert_eq!(cancelled, vec![action(902, 2, 1)]);
        assert!(!realm.presence.duels.busy(2));
    }

    #[test]
    fn a_duel_asked_ends_when_one_of_the_two_leaves_the_map() {
        let (mut realm, mut s, rx) = trio();
        realm.handle(&mut s[0], "GA9002");
        heard(&rx[2]);
        realm.presence.leave(2);
        assert!(!realm.presence.duels.busy(1), "the ask is gone for both");
        assert_eq!(heard(&rx[2]), vec![ServerMessage::MapActors(vec![ActorChange::Leave(2)]), action(902, 2, 1)]);
    }

    #[test]
    fn only_the_asked_accepts_and_a_duel_not_asked_is_ignored() {
        let (mut realm, mut s, _rx) = trio();
        assert!(realm.handle(&mut s[1], "GA9011").messages.is_empty(), "nothing was asked");
        realm.handle(&mut s[0], "GA9002");
        assert!(realm.handle(&mut s[2], "GA9011").messages.is_empty(), "a third one cannot accept");
        assert!(realm.fights.find_by_hero(1).is_none());
    }

    #[test]
    fn an_accepted_duel_puts_both_in_a_fight_of_kind_0_with_no_time_and_a_cancel_button() {
        let (realm, s, rx, reply) = accepted();
        assert_eq!(reply[0], action(901, 1, 2));
        let ServerMessage::FightJoined(join) = &reply[1] else { panic!("{reply:?}") };
        assert_eq!((join.kind, join.duel, join.cancel_button, join.time_ms), (0, true, true, 0));
        assert!(matches!(&reply[2], ServerMessage::FightPlaces(p) if p.my_team == 1), "Belle is team 1: {reply:?}");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        assert_eq!(realm.fights.find_by_hero(2), Some(id));
        assert_eq!(s[1].fight, Some(id));
        assert!(!realm.presence.duels.busy(1) && !realm.presence.duels.busy(2));
        // Bow heard the map's answer, then the fight on its own connection
        let bow = heard(&rx[0]);
        assert_eq!(bow[0], action(901, 1, 2));
        let at = bow.iter().position(|m| matches!(m, ServerMessage::FightJoined(j) if j.kind == 0)).expect("the join");
        assert!(matches!(&bow[at + 1], ServerMessage::FightPlaces(p) if p.my_team == 0), "{bow:?}");
        // Chris saw both leave the map
        let chris = heard(&rx[2]);
        assert!(chris.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(1)])), "{chris:?}");
        assert!(chris.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(2)])), "{chris:?}");
    }

    #[test]
    fn the_character_a_fight_was_started_for_takes_it_up_at_its_next_line() {
        let (mut realm, mut s, _rx) = trio();
        realm.handle(&mut s[0], "GA9002");
        realm.handle(&mut s[1], "GA9011");
        let id = realm.fights.find_by_hero(1).unwrap();
        assert_eq!(s[0].fight, None, "Bow's session does not know yet");
        // Bow's session did not start it: it takes the fight up when its next line comes
        let ready = realm.handle(&mut s[0], "GR1").messages;
        assert_eq!(s[0].fight, Some(id));
        assert!(matches!(ready[0], ServerMessage::FighterReady { ready: true, id: 1 }), "{ready:?}");
    }

    #[test]
    fn a_duel_goes_to_its_end_and_takes_nothing_from_the_loser() {
        let (mut realm, mut s, _rx, _) = accepted();
        let energy = realm.characters.get(CharacterId(2)).unwrap().energy;
        let ended = play_out(&mut realm, &mut s, 2);
        let end = ending_of(&ended);
        assert_eq!(end.kind, 0);
        assert_eq!(end.entries.iter().map(|e| (e.id, e.situation)).collect::<Vec<_>>(), vec![(1, 2), (2, 0)]);
        let belle = realm.characters.get(CharacterId(2)).unwrap();
        assert_eq!(belle.energy, energy, "a duel is no loss of energy");
        assert!(belle.life.is_none_or(|life| life > 1), "nor of life: she is not left with one point");
        assert_eq!(belle.standing, Standing::default());
        assert!(realm.fights.find_by_hero(1).is_none() && realm.fights.find_by_hero(2).is_none());
        assert!(realm.presence.fight_conn(2).is_none());
        // Belle is back on the map at her next line
        assert!(s[1].fight.is_some(), "her session finds the end at its next line");
        realm.handle(&mut s[1], "GI");
        assert!(s[1].fight.is_none());
    }

    #[test]
    fn two_sides_that_differ_fight_and_the_attack_is_heard_by_the_map() {
        let (mut realm, mut s, rx) = trio();
        side(&mut realm, 1, 1, 0);
        side(&mut realm, 2, 2, 0);
        let reply = realm.handle(&mut s[0], "GA9062").messages;
        assert_eq!(reply[0], action(906, 1, 2));
        let ServerMessage::FightJoined(join) = &reply[1] else { panic!("{reply:?}") };
        assert_eq!((join.kind, join.duel, join.cancel_button, join.time_ms), (1, true, false, 45_000));
        assert_eq!(heard(&rx[2])[0], action(906, 1, 2), "the map heard the attack");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        assert_eq!(realm.fights.get(id).unwrap().pvp, Some(PvpKind::Aggression));
        assert_eq!(realm.fights.find_by_hero(2), Some(id));
    }

    #[test]
    fn a_duel_asked_of_a_dishonored_character_in_that_super_area_is_an_attack_at_once() {
        let (mut realm, mut s, _rx) = trio();
        let map = realm.start.0;
        // no dishonor: the asking is a duel, waiting for an answer
        side(&mut realm, 2, 1, 0);
        realm.quest_books.set_positions(std::collections::BTreeMap::from([(map, (0, 0, DUEL_AGGRESSION_SUPER_AREA))]));
        realm.handle(&mut s[0], "GA9002");
        assert!(realm.fights.find_by_hero(1).is_none(), "a plain duel waits");
        realm.handle(&mut s[0], "GA902");
        // another super area: a plain duel too
        realm.characters.get_mut(CharacterId(2)).unwrap().standing.dishonor = 1;
        realm.quest_books.set_positions(std::collections::BTreeMap::from([(map, (0, 0, 0))]));
        realm.handle(&mut s[0], "GA9002");
        assert!(realm.fights.find_by_hero(1).is_none());
        realm.handle(&mut s[0], "GA902");
        // dishonored target, in that super area: the fight of an aggression, and nothing on the asker's honor
        realm.quest_books.set_positions(std::collections::BTreeMap::from([(map, (0, 0, DUEL_AGGRESSION_SUPER_AREA))]));
        let reply = realm.handle(&mut s[0], "GA9002").messages;
        assert_eq!(reply[0], action(906, 1, 2));
        let id = realm.fights.find_by_hero(1).expect("the fight");
        assert_eq!(realm.fights.get(id).unwrap().pvp, Some(PvpKind::Aggression));
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().standing.dishonor, 0);
    }

    #[test]
    fn the_same_side_and_two_neutrals_cannot_attack_each_other() {
        let (mut realm, mut s, _rx) = trio();
        assert!(realm.handle(&mut s[0], "GA9062").messages.is_empty(), "two neutrals");
        side(&mut realm, 1, 1, 0);
        side(&mut realm, 2, 1, 0);
        assert!(realm.handle(&mut s[0], "GA9062").messages.is_empty(), "the same side");
        assert!(realm.fights.find_by_hero(1).is_none());
        // a neutral may attack a side, and a side a neutral
        side(&mut realm, 3, 0, 0);
        assert!(!realm.handle(&mut s[0], "GA9063").messages.is_empty());
    }

    #[test]
    fn a_character_already_in_a_fight_cannot_be_attacked() {
        let (mut realm, mut s, _rx, _) = accepted();
        side(&mut realm, 1, 1, 0);
        side(&mut realm, 3, 2, 0);
        assert!(realm.handle(&mut s[2], "GA9061").messages.is_empty(), "Bow is in the duel");
    }

    #[test]
    fn attacking_a_neutral_dishonors_the_attacker_and_brings_its_wings_out() {
        let (mut realm, mut s, _rx) = trio();
        side(&mut realm, 1, 1, 0);
        realm.characters.get_mut(CharacterId(1)).unwrap().standing.wings = false;
        let reply = realm.handle(&mut s[0], "GA9062").messages;
        assert_eq!(reply[0], crate::session::dialog::im_message("084", Some("1".into())));
        let standing = realm.characters.get(CharacterId(1)).unwrap().standing;
        assert_eq!((standing.dishonor, standing.wings), (1, true));
        assert!(reply.contains(&action(906, 1, 2)));
        // the neutral target gives nothing: no honor either way
        let ended = play_out(&mut realm, &mut s, 2);
        let end = ending_of(&ended);
        let winner = &end.entries[0];
        assert_eq!((winner.id, winner.xp_won), (1, 0), "a neutral target gives no honor");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().standing.honor, 0);
    }

    #[test]
    fn the_winner_of_an_attack_gains_honor_and_the_loser_loses_it_and_the_energy() {
        let (mut realm, mut s, _rx) = trio();
        side(&mut realm, 1, 1, 0);
        side(&mut realm, 2, 2, 1000);
        realm.handle(&mut s[0], "GA9062");
        let ended = play_out(&mut realm, &mut s, 2);
        let end = ending_of(&ended);
        assert_eq!(end.kind, 1);
        // winner: 100 + 3 (its grade is one under the loser's) + 15 for the one foe; loser: grade 2 over grade 1, -(100 + 1 + 3 + 5)
        let (win, lose) = (&end.entries[0], &end.entries[1]);
        assert_eq!((win.id, win.situation, win.xp_won, win.xp), (1, 2, 118, 118));
        assert_eq!((lose.id, lose.situation, lose.xp_won, lose.xp), (2, 0, -109, 891));
        assert_eq!(lose.pvp.as_ref().map(|p| p.grade), Some(2));
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().standing.honor, 118);
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().standing.honor, 891);
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().energy, 10_000 - 50, "ten for each level");
        // the winner heard the notice of honor won and its new sheet
        assert!(ended.contains(&crate::session::dialog::im_message("080", Some("118".into()))), "{ended:?}");
        assert!(ended.iter().any(|m| matches!(m, ServerMessage::Stats(_))));
    }

    #[test]
    fn a_loser_with_less_honor_than_the_loss_goes_to_zero_and_not_below() {
        let (mut realm, mut s, _rx) = trio();
        side(&mut realm, 1, 1, 0);
        side(&mut realm, 2, 2, 40);
        realm.handle(&mut s[0], "GA9062");
        let ended = play_out(&mut realm, &mut s, 2);
        let lose = &ending_of(&ended).entries[1];
        assert_eq!((lose.xp, lose.xp_won), (0, -40));
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().standing.honor, 0);
    }

    #[test]
    fn a_winner_with_dishonor_gets_one_point_back() {
        let (mut realm, mut s, _rx) = trio();
        side(&mut realm, 1, 1, 0);
        side(&mut realm, 2, 2, 0);
        realm.characters.get_mut(CharacterId(1)).unwrap().standing.dishonor = 2;
        realm.handle(&mut s[0], "GA9062");
        let ended = play_out(&mut realm, &mut s, 2);
        let win = &ending_of(&ended).entries[0];
        assert_eq!(win.pvp.as_ref().map(|p| (p.dishonor, p.dishonor_won)), Some((1, -1)));
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().standing.dishonor, 1);
    }

    #[test]
    fn the_attacker_may_lose_and_the_second_team_wins() {
        let (mut realm, mut s, _rx) = trio();
        side(&mut realm, 1, 1, 600);
        side(&mut realm, 2, 2, 0);
        realm.handle(&mut s[0], "GA9062");
        let ended = play_out(&mut realm, &mut s, 1);
        let end = ending_of(&ended);
        assert_eq!((end.entries[0].id, end.entries[0].situation), (2, 2), "Belle won");
        assert_eq!((end.entries[1].id, end.entries[1].situation), (1, 0));
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().energy, 10_000 - 50);
        assert!(realm.characters.get(CharacterId(1)).unwrap().standing.honor < 600);
    }
}
