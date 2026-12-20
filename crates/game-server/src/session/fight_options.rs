//! The fights seen from the map and from their chiefs (spec 41 §30): `fL` lists the fights of the map, `fD<id>` says who is
//! in one, `fN`, `fP`, `fH` and `fS` turn the options of a team on and off (the whole map hears `Go`), and `GQ` leaves a
//! fight in its placement (a team member leaves or is expelled, the chief cancels the fight).

use super::*;
use crate::fight::{Departure, FightOption};

impl Session {
    /// `fL`: the fights on the map of the character, in the order they began.
    pub(super) fn fight_list(&self, world: &World) -> Reply {
        let Some((map, _)) = self.place else {
            return Reply::default();
        };
        let side_of = |id: i64| world.characters.get(CharacterId(id)).map_or(0, |c| i32::from(c.standing.side));
        let mut ids: Vec<FightId> = world.fights.ids();
        ids.sort_unstable();
        let list = ids
            .into_iter()
            .filter_map(|id| world.fights.get(id).filter(|f| f.map == map).map(|f| f.listing(i64::from(id), side_of)))
            .collect();
        Reply { messages: vec![ServerMessage::FightList(list)], close: false }
    }

    /// `fD<id>`: who is in the fight `id` of the map; nothing for a fight that is not on it.
    pub(super) fn fight_details(&self, id: i64, world: &World) -> Reply {
        let (Some((map, _)), Ok(key)) = (self.place, FightId::try_from(id)) else {
            return Reply::default();
        };
        let Some(fight) = world.fights.get(key).filter(|f| f.map == map) else {
            return Reply::default();
        };
        let name_of = |hero: i64| {
            world.characters.get(CharacterId(hero)).map(|c| (c.name.clone(), i32::try_from(c.level).unwrap_or(0)))
        };
        Reply { messages: vec![ServerMessage::FightDetails(fight.details(id, name_of))], close: false }
    }

    /// `fN`, `fP`, `fH`, `fS`: the chief of a team turns an option on or off. The map hears `Go<+|-><option><chief>`, and
    /// the fight hears the notice (the team's, or for the spectators the whole fight's with the chief's name). Anyone who
    /// is not a chief gets `BN`.
    pub(super) fn fight_option(&mut self, option: FightOption, world: &mut World) -> Reply {
        let me = self.hero();
        let Some(id) = self.fight else {
            return Reply::default();
        };
        let Some(fight) = world.fights.get_mut(id) else {
            return Reply::default();
        };
        let Some(on) = fight.toggle_option(me, option) else {
            return Reply { messages: vec![ServerMessage::Nothing], close: false };
        };
        let map = fight.map;
        let kick = on && option == FightOption::BlockSpectators;
        let team = fight.team_of_hero(me);
        let (yes, no) = option.notices();
        let params = (option == FightOption::BlockSpectators)
            .then(|| world.characters.get(CharacterId(me)).map(|c| c.name.clone()))
            .flatten();
        let notice = super::dialog::im_message(if on { yes } else { no }, params);
        let hearers: Vec<i64> =
            if option == FightOption::BlockSpectators { fight.heroes.clone() } else { fight.team_heroes(team) };
        let go = ServerMessage::FightOption { on, option: option.letter(), owner: me };
        world.presence.send_to_map(map, self.link, go.clone());
        for hero in hearers.iter().copied().filter(|&h| h != me) {
            world.presence.send_to_character(hero, go.clone());
            world.presence.send_to_character(hero, notice.clone());
        }
        let others: Vec<i64> = fight.heroes.iter().copied().filter(|h| !hearers.contains(h)).collect();
        for hero in others {
            world.presence.send_to_character(hero, go.clone());
        }
        if kick {
            super::fight_watch::kick_spectators(world, id);
        }
        Reply { messages: vec![go, notice], close: false }
    }

    /// `GQ` in a fight that started: the character gives up (spec 41 §11 and §12). It leaves the fight dead, as a
    /// character that is away for too long does, so the fight is lost for it with the energy loss of the end; when its team
    /// has no fighter left the fight ends and the character gets its end, and when others still fight it is back on its
    /// map and the fight goes on without it.
    fn give_up_fight(&mut self, id: crate::fights::FightId, world: &mut World) -> Reply {
        let me = self.hero();
        let Some(fight) = world.fights.get_mut(id) else {
            return Reply::default();
        };
        let Some(grid) = world.maps.grid(fight.map) else {
            return Reply::default();
        };
        if fight.has_left(me) {
            return Reply::default();
        }
        let messages = fight.leave(me, &grid, &world.spells.table);
        let finished = fight.outcome().is_some();
        if finished {
            return self.after_fight(messages, world);
        }
        self.tell_others(&messages, world);
        world.presence.leave_fight(me);
        self.fight = None;
        self.pending = None;
        if let Some(id) = self.selected {
            self.follow_table(id, world);
        }
        Reply { messages: vec![ServerMessage::FightLeft], close: false }
    }

    /// `GQ[<id>]`: the character leaves its fight while it is in its placement, or (the chief) expels the teammate `id`.
    /// A character that leaves or is expelled hears `GV` and is back on the map; the others of the fight hear
    /// `GM|-<id>`. The chief leaving cancels the fight: everyone hears `GV` and a group of monsters is back on the map.
    pub(super) fn leave_placement(&mut self, target: Option<i64>, world: &mut World) -> Reply {
        let me = self.hero();
        let Some(id) = self.fight else {
            return Reply::default();
        };
        let Some(fight) = world.fights.get_mut(id) else {
            return Reply::default();
        };
        if fight.spectators.contains(&me) {
            return self.stop_spectating(world);
        }
        if fight.started && target.is_none() && fight.pvp.is_none() && fight.heroes.contains(&me) {
            return self.give_up_fight(id, world);
        }
        let Some(departure) = fight.leave_placement(me, target) else {
            return Reply::default();
        };
        let gone: Vec<i64> = match departure {
            Departure::Left(who) => vec![who],
            Departure::Cancelled => fight.heroes.clone(),
        };
        let remaining = fight.heroes.clone();
        let (map, group) = (fight.map, fight.group);
        let flag = fight.flag.as_ref().filter(|f| !f.gone).map(|f| f.chief.id);
        // who leaves by itself (or cancels) pays energy, unless the fight is a duel (spec 41 §38)
        let mut paid = Vec::new();
        if target.is_none() && gone.contains(&me) {
            let cell = self.place.map_or(0, |p| p.1);
            paid = super::fight_watch::leave_penalty(world, id, me, map, cell);
        }
        let left = ServerMessage::FightLeft;
        for &who in &gone {
            let leave = ServerMessage::MapActors(vec![ActorChange::Leave(who)]);
            for &hero in remaining.iter().filter(|&&h| h != me && !gone.contains(&h)) {
                world.presence.send_to_character(hero, leave.clone());
            }
            if who != me {
                world.presence.send_to_character(who, left.clone());
                world.presence.leave_fight(who);
            }
        }
        if departure == Departure::Cancelled {
            world.fights.remove(id);
            if let Some(chief) = flag {
                world.presence.send_to_map(map, None, ServerMessage::FightFlagGone(chief));
            }
            super::fight_watch::tell_fight_count(world, map);
            if let Some(group) = group {
                let back = combat::group_now(
                    world.monsters,
                    world.maps,
                    world.npcs,
                    world.presence,
                    map,
                    (GROUP_ID - group) as usize,
                );
                if let Some(back) = back {
                    world.presence.group_lost(map, group, back.actor);
                }
            }
        }
        if !gone.contains(&me) {
            // the chief that expelled someone hears it leave, as the others do
            let messages = gone.iter().map(|&who| ServerMessage::MapActors(vec![ActorChange::Leave(who)])).collect();
            return Reply { messages, close: false };
        }
        // this character is out of the fight: back on its cell of the map
        world.presence.leave_fight(me);
        self.fight = None;
        self.pending = None;
        // who still has energy after paying goes to its save point, as the game does at the end of a left fight
        let alive = !paid.is_empty() && world.characters.get(CharacterId(me)).is_some_and(|c| c.energy != energy::DEAD);
        let warp = alive
            .then(|| world.characters.save_point_or(CharacterId(me), world.start_of(CharacterId(me))))
            .flatten()
            .filter(|p| world.maps.get(p.0).is_some());
        if let Some(place) = warp {
            world.places.lock().unwrap_or_else(|p| p.into_inner()).insert(CharacterId(me), place);
        }
        self.follow_table(CharacterId(me), world);
        let mut messages = vec![left];
        messages.extend(paid);
        if let Some((map, entry)) = warp.and_then(|p| world.maps.get(p.0).map(|e| (p.0, e))) {
            messages.push(ServerMessage::MapData {
                map: MapId(map),
                data: MapDate(entry.date.clone()),
                key: MapKey(entry.key.clone()),
            });
        }
        Reply { messages, close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::Standing;
    use crate::session::test_support::*;
    use retro_protocol::fight::{FightListing, TeamListing};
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

    /// Bow asks Belle for a duel and she accepts: both in the placement (fight 1), Bow team 0 and Belle team 1.
    fn duel() -> (Realm, [Session; 3], [Receiver<ServerMessage>; 3]) {
        let (mut realm, mut s, rx) = trio();
        realm.handle(&mut s[0], "GA9002");
        realm.handle(&mut s[1], "GA9011");
        realm.handle(&mut s[0], "GR0");
        rx.iter().for_each(|rx| while rx.try_recv().is_ok() {});
        (realm, s, rx)
    }

    fn side(realm: &mut Realm, id: i64, side: u8) {
        realm.characters.get_mut(CharacterId(id)).unwrap().standing = Standing::joined(side);
    }

    fn go(on: bool, option: char, owner: i64) -> ServerMessage {
        ServerMessage::FightOption { on, option, owner }
    }

    fn notice(code: &str) -> ServerMessage {
        super::super::dialog::im_message(code, None)
    }

    #[test]
    fn the_list_of_the_map_is_empty_until_a_fight_begins_and_then_has_its_two_teams() {
        let (mut realm, mut s, _rx) = trio();
        assert_eq!(realm.handle(&mut s[2], "fL").messages, vec![ServerMessage::FightList(Vec::new())]);
        realm.handle(&mut s[0], "GA9002");
        realm.handle(&mut s[1], "GA9011");
        let team = TeamListing { kind: 0, alignment: 0, size: 1 };
        let ServerMessage::FightList(list) = realm.handle(&mut s[2], "fL").messages.remove(0) else { panic!() };
        assert_eq!(list, vec![FightListing { id: 1, started: None, teams: [team, team] }]);
        // a fight started shows its time
        realm.handle(&mut s[0], "GR1");
        realm.handle(&mut s[1], "GR1");
        let ServerMessage::FightList(list) = realm.handle(&mut s[2], "fL").messages.remove(0) else { panic!() };
        assert_eq!(list[0].started, Some(0));
    }

    #[test]
    fn an_attack_lists_the_side_of_each_chief_and_a_fight_of_another_map_is_not_listed() {
        let (mut realm, mut s, _rx) = trio();
        side(&mut realm, 1, 1);
        side(&mut realm, 2, 2);
        realm.handle(&mut s[0], "GA9062");
        let ServerMessage::FightList(list) = realm.handle(&mut s[2], "fL").messages.remove(0) else { panic!() };
        assert_eq!((list[0].teams[0].alignment, list[0].teams[1].alignment), (1, 2));
        realm.fights.get_mut(1).unwrap().map += 1;
        assert_eq!(realm.handle(&mut s[2], "fL").messages, vec![ServerMessage::FightList(Vec::new())]);
        assert!(realm.handle(&mut s[2], "fD1").messages.is_empty(), "nor its details");
    }

    #[test]
    fn the_details_name_who_is_in_each_team_and_an_unknown_fight_says_nothing() {
        let (mut realm, mut s, _rx) = duel();
        let level = realm.characters.get(CharacterId(1)).unwrap().level as i32;
        let ServerMessage::FightDetails(d) = realm.handle(&mut s[2], "fD1").messages.remove(0) else { panic!() };
        assert_eq!(d.id, 1);
        assert_eq!(d.teams[0], vec![("Bow".to_owned(), level)]);
        assert_eq!(d.teams[1][0].0, "Belle");
        assert!(realm.handle(&mut s[2], "fD9").messages.is_empty());
    }

    #[test]
    fn the_chief_turns_an_option_on_and_off_and_the_map_and_the_fight_hear_it() {
        let (mut realm, mut s, rx) = duel();
        for (line, letter, on, off) in
            [("fN", 'A', "095", "096"), ("fP", 'P', "093", "094"), ("fH", 'H', "0103", "0104")]
        {
            let reply = realm.handle(&mut s[0], line).messages;
            assert_eq!(reply, vec![go(true, letter, 1), notice(on)], "{line}");
            let chris = heard(&rx[2]);
            assert_eq!(chris, vec![go(true, letter, 1)], "the map hears it: {line}");
            let belle = heard(&rx[1]);
            assert_eq!(
                belle,
                vec![go(true, letter, 1)],
                "the other side hears the option, not the team's notice: {line}"
            );
            heard(&rx[0]);
            let reply = realm.handle(&mut s[0], line).messages;
            assert_eq!(reply, vec![go(false, letter, 1), notice(off)], "{line}");
            heard(&rx[1]);
            heard(&rx[2]);
        }
        assert_eq!(realm.fights.get(1).unwrap().options, crate::fight::FightOptions::default());
    }

    #[test]
    fn a_joiner_that_is_not_a_chief_gets_nothing_and_the_spectators_are_the_whole_fights() {
        let (mut realm, mut s, rx) = duel();
        realm.handle(&mut s[2], "GA903;1");
        assert_eq!(s[2].fight, Some(1), "Chris joined Bow's team");
        heard(&rx[0]);
        assert_eq!(realm.handle(&mut s[2], "fN").messages, vec![ServerMessage::Nothing]);
        assert!(!realm.fights.get(1).unwrap().options.teams[0].block_joiners);
        // the spectators: a notice with the chief's name to every fighter, and the Go
        let reply = realm.handle(&mut s[1], "fS").messages;
        let named = super::super::dialog::im_message("040", Some("Belle".into()));
        assert_eq!(reply, vec![go(true, 'S', 2), named.clone()]);
        assert!(realm.fights.get(1).unwrap().options.block_spectators);
        for k in [0, 2] {
            let heard = heard(&rx[k]);
            assert!(heard.contains(&named) && heard.contains(&go(true, 'S', 2)), "{k}: {heard:?}");
        }
    }

    #[test]
    fn a_character_joins_a_fight_between_characters_in_the_team_of_the_one_it_names() {
        let (mut realm, mut s, rx) = duel();
        let reply = realm.handle(&mut s[2], "GA903;2").messages;
        assert!(matches!(&reply[0], ServerMessage::FightJoined(j) if j.kind == 0), "{reply:?}");
        assert!(matches!(&reply[1], ServerMessage::FightPlaces(p) if p.my_team == 1), "{reply:?}");
        let fight = realm.fights.get(1).unwrap();
        assert_eq!((fight.team_heroes(0), fight.team_heroes(1)), (vec![1], vec![2, 3]));
        assert_eq!(fight.team_of_hero(3), 1);
        assert_eq!(fight.chief(1), Some(2), "the first of the team stays its chief");
        let bow = heard(&rx[0]);
        assert!(bow.iter().any(|m| matches!(m, ServerMessage::MapActors(_))), "the others see it: {bow:?}");
    }

    #[test]
    fn a_blocked_team_and_a_party_only_team_refuse_with_the_letter_f() {
        // Bow and Belle are in a party before the duel; Chris is in none
        let (mut realm, mut s, _rx) = trio();
        realm.handle(&mut s[0], "PIBelle");
        realm.handle(&mut s[1], "PA");
        assert!(realm.presence.parties.group(1).is_some());
        realm.handle(&mut s[0], "GA9002");
        realm.handle(&mut s[1], "GA9011");
        let refused = ServerMessage::GameAction { action: None, kind: 903, fields: vec!["1".into(), "f".into()] };
        realm.handle(&mut s[0], "fN");
        assert_eq!(realm.handle(&mut s[2], "GA903;1").messages, vec![refused.clone()]);
        assert!(s[2].fight.is_none());
        // the block off, party only on
        realm.handle(&mut s[0], "fN");
        realm.handle(&mut s[0], "fP");
        assert_eq!(realm.handle(&mut s[2], "GA903;1").messages, vec![refused]);
        // the other team has no option on: Chris joins it
        assert!(matches!(&realm.handle(&mut s[2], "GA903;2").messages[0], ServerMessage::FightJoined(_)));
    }

    #[test]
    fn a_member_of_the_party_of_the_chief_joins_a_party_only_team() {
        let (mut realm, mut s, _rx) = duel();
        realm.handle(&mut s[0], "PIChris");
        realm.handle(&mut s[2], "PA");
        realm.handle(&mut s[0], "fP");
        assert!(matches!(&realm.handle(&mut s[2], "GA903;1").messages[0], ServerMessage::FightJoined(_)));
        assert_eq!(realm.fights.get(1).unwrap().team_heroes(0), vec![1, 3]);
    }

    #[test]
    fn an_attack_takes_only_joiners_of_the_side_of_the_team_it_joins() {
        let (mut realm, mut s, _rx) = trio();
        side(&mut realm, 1, 1);
        side(&mut realm, 2, 2);
        realm.handle(&mut s[0], "GA9062");
        let refused = ServerMessage::GameAction { action: None, kind: 903, fields: vec!["1".into(), "f".into()] };
        // a neutral joiner, then one of the other side, are refused by the team of Bow
        assert_eq!(realm.handle(&mut s[2], "GA903;1").messages, vec![refused.clone()]);
        side(&mut realm, 3, 2);
        assert_eq!(realm.handle(&mut s[2], "GA903;1").messages, vec![refused]);
        // Chris is of Belle's side
        let reply = realm.handle(&mut s[2], "GA903;2").messages;
        assert!(matches!(&reply[0], ServerMessage::FightJoined(j) if j.kind == 1), "{reply:?}");
        assert_eq!(realm.fights.get(1).unwrap().team_heroes(1), vec![2, 3]);
    }

    #[test]
    fn a_character_that_leaves_the_placement_is_back_on_the_map_and_the_others_see_it_go() {
        let (mut realm, mut s, rx) = duel();
        realm.handle(&mut s[2], "GA903;1");
        heard(&rx[0]);
        let reply = realm.handle(&mut s[2], "GQ").messages;
        assert_eq!(reply, vec![ServerMessage::FightLeft]);
        assert!(s[2].fight.is_none() && realm.presence.fight_conn(3).is_none());
        assert_eq!(realm.fights.get(1).unwrap().heroes, vec![1, 2]);
        let bow = heard(&rx[0]);
        assert!(bow.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(3)])), "{bow:?}");
        // it asks for the map content again, as after any fight
        assert!(realm.handle(&mut s[2], "GI").messages.len() > 1);
    }

    #[test]
    fn the_chief_expels_a_teammate_but_no_one_else_does_and_the_chief_cannot_be_expelled() {
        let (mut realm, mut s, rx) = duel();
        realm.handle(&mut s[2], "GA903;1");
        // Chris is no chief; Bow cannot be expelled and Belle is of the other team
        assert!(realm.handle(&mut s[2], "GQ1").messages.is_empty());
        assert!(realm.handle(&mut s[0], "GQ1").messages.is_empty());
        assert!(realm.handle(&mut s[0], "GQ2").messages.is_empty());
        assert_eq!(realm.fights.get(1).unwrap().heroes, vec![1, 2, 3]);
        heard(&rx[2]);
        let reply = realm.handle(&mut s[0], "GQ3").messages;
        assert_eq!(reply, vec![ServerMessage::MapActors(vec![ActorChange::Leave(3)])]);
        assert_eq!(heard(&rx[2]), vec![ServerMessage::FightLeft]);
        assert_eq!(realm.fights.get(1).unwrap().heroes, vec![1, 2]);
        // its session finds out at the next line
        realm.handle(&mut s[2], "GI");
        assert!(s[2].fight.is_none());
    }

    #[test]
    fn the_chief_that_leaves_cancels_the_fight_for_everyone() {
        let (mut realm, mut s, rx) = duel();
        let reply = realm.handle(&mut s[0], "GQ").messages;
        assert_eq!(reply, vec![ServerMessage::FightLeft]);
        assert_eq!(heard(&rx[1]), vec![ServerMessage::FightLeft]);
        assert!(realm.fights.get(1).is_none());
        assert!(realm.presence.fight_conn(1).is_none() && realm.presence.fight_conn(2).is_none());
        realm.handle(&mut s[1], "GI");
        assert!(s[1].fight.is_none());
    }

    /// The duel of Bow and Belle, started (both ready), with Chris on the map and every listener emptied.
    fn started_duel() -> (Realm, [Session; 3], [Receiver<ServerMessage>; 3]) {
        let (mut realm, mut s, rx) = duel();
        realm.handle(&mut s[0], "GR1");
        realm.handle(&mut s[1], "GR1");
        rx.iter().for_each(|rx| while rx.try_recv().is_ok() {});
        (realm, s, rx)
    }

    #[test]
    fn a_fight_shows_its_flag_to_the_map_until_it_starts() {
        let (mut realm, mut s, rx) = trio();
        realm.handle(&mut s[0], "GA9002");
        realm.handle(&mut s[1], "GA9011");
        let seen = heard(&rx[2]);
        let flag = seen.iter().find_map(|m| match m {
            ServerMessage::FightFlag { kind, chief, other } => Some((*kind, chief.id, other.id)),
            _ => None,
        });
        assert_eq!(flag, Some((0, 1, 2)), "{seen:?}");
        realm.handle(&mut s[0], "GR1");
        realm.handle(&mut s[1], "GR1");
        realm.handle(&mut s[2], "fL");
        assert!(heard(&rx[2]).contains(&ServerMessage::FightFlagGone(1)));
    }

    #[test]
    fn a_character_watches_a_fight_that_started_and_hears_it_and_the_fight_hears_its_name() {
        let (mut realm, mut s, rx) = started_duel();
        let reply = realm.handle(&mut s[2], "GA9031").messages;
        assert!(matches!(&reply[0], ServerMessage::FightJoined(j) if j.spectator && j.state == 3), "{reply:?}");
        assert_eq!(realm.fights.get(1).unwrap().spectators, vec![3]);
        assert!(heard(&rx[0]).iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "036")));
        // what the fight does reaches the spectator
        realm.handle(&mut s[0], "Gt");
        realm.handle(&mut s[1], "Gt");
        assert!(!heard(&rx[2]).is_empty());
    }

    #[test]
    fn a_fight_in_its_placement_and_an_unknown_fight_cannot_be_watched() {
        let (mut realm, mut s, _rx) = duel();
        let refused = vec![notice("157")];
        assert_eq!(realm.handle(&mut s[2], "GA9031").messages, refused);
        assert_eq!(realm.handle(&mut s[2], "GA9039").messages, refused);
        assert!(realm.fights.get(1).unwrap().spectators.is_empty());
    }

    #[test]
    fn blocking_the_spectators_sends_the_watching_ones_back_and_refuses_new_ones() {
        let (mut realm, mut s, rx) = started_duel();
        realm.handle(&mut s[2], "GA9031");
        heard(&rx[2]);
        realm.handle(&mut s[0], "fS");
        assert!(heard(&rx[2]).contains(&ServerMessage::FightLeft));
        assert!(realm.fights.get(1).unwrap().spectators.is_empty());
        assert_eq!(realm.handle(&mut s[2], "GA9031").messages, vec![notice("157")]);
    }

    #[test]
    fn a_spectator_that_leaves_is_back_on_the_map() {
        let (mut realm, mut s, _rx) = started_duel();
        realm.handle(&mut s[2], "GA9031");
        assert_eq!(realm.handle(&mut s[2], "GQ").messages, vec![ServerMessage::FightLeft]);
        assert!(s[2].fight.is_none() && realm.presence.fight_conn(3).is_none());
        assert!(realm.fights.get(1).unwrap().spectators.is_empty());
    }

    #[test]
    fn the_chief_that_cancels_an_attack_loses_energy_and_a_duel_costs_none() {
        let (mut realm, mut s, _rx) = trio();
        side(&mut realm, 1, 1);
        side(&mut realm, 2, 2);
        realm.handle(&mut s[0], "GA9062");
        let level = realm.characters.get(CharacterId(1)).unwrap().level;
        let reply = realm.handle(&mut s[0], "GQ").messages;
        let loss = 10 * i64::from(level);
        let notice = ServerMessage::Info { code: "034".into(), params: Some(loss.to_string()) };
        assert!(reply.contains(&notice), "{reply:?}");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().energy, crate::energy::MAX_ENERGY - loss);
        let (mut realm, mut s, _rx) = duel();
        realm.handle(&mut s[0], "GQ");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().energy, crate::energy::MAX_ENERGY);
    }

    #[test]
    fn the_one_that_cancels_an_attack_with_energy_left_goes_to_its_save_point() {
        let (mut realm, mut s, _rx) = trio();
        side(&mut realm, 1, 1);
        side(&mut realm, 2, 2);
        let here = s[0].place.unwrap().0;
        let save = here + 1000;
        let grid = realm.maps.grid(here).unwrap();
        realm.maps = MapIndex::with(&[(here, "synthetic", "ab"), (save, "synthetic", "cd")]);
        realm.maps.set_grid(here, grid.clone());
        realm.maps.set_grid(save, grid);
        realm.characters.set_save_point(CharacterId(1), (save, 300));
        realm.handle(&mut s[0], "GA9062");
        let reply = realm.handle(&mut s[0], "GQ").messages;
        assert!(reply.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == save)), "{reply:?}");
        assert_eq!(s[0].place, Some((save, 300)));
        // a duel costs nothing and warps nobody
        let (mut realm, mut s, _rx) = duel();
        realm.characters.set_save_point(CharacterId(1), (save, 300));
        let reply = realm.handle(&mut s[0], "GQ").messages;
        assert!(!reply.iter().any(|m| matches!(m, ServerMessage::MapData { .. })), "{reply:?}");
    }

    #[test]
    fn a_team_member_that_leaves_an_attack_loses_energy_but_one_that_is_expelled_does_not() {
        let (mut realm, mut s, _rx) = trio();
        side(&mut realm, 1, 1);
        side(&mut realm, 2, 2);
        side(&mut realm, 3, 1);
        realm.handle(&mut s[0], "GA9062");
        assert!(matches!(&realm.handle(&mut s[2], "GA903;1").messages[0], ServerMessage::FightJoined(_)));
        realm.handle(&mut s[0], "GQ3");
        assert_eq!(realm.characters.get(CharacterId(3)).unwrap().energy, crate::energy::MAX_ENERGY, "expelled");
        realm.handle(&mut s[2], "GA903;1");
        let reply = realm.handle(&mut s[2], "GQ").messages;
        assert!(reply.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "034")), "{reply:?}");
        assert!(realm.characters.get(CharacterId(3)).unwrap().energy < crate::energy::MAX_ENERGY);
    }

    #[test]
    fn nothing_leaves_a_fight_that_began() {
        let (mut realm, mut s, _rx) = duel();
        realm.handle(&mut s[0], "GR1");
        realm.handle(&mut s[1], "GR1");
        assert!(realm.fights.get(1).unwrap().started);
        assert!(realm.handle(&mut s[0], "GQ").messages.is_empty());
        assert!(realm.fights.get(1).is_some());
    }
}
