//! The marks a fighter asks for in a fight (spec 41 §35): `Gdi<challenge>` points out the target of a challenge to the one
//! who asks, `Gf<cell>` shows a cell to the whole team of the one who asks.

use super::*;

impl Session {
    /// `Gdi<challenge>`: the answer is the `Gf` of the target of the challenge. Nothing outside a fight, for a challenge the
    /// fight does not have, or for one that points at nobody.
    pub(super) fn challenge_target(&self, challenge: u32, world: &World) -> Reply {
        let Some(fight) = self.fight.and_then(|id| world.fights.get(id)) else {
            return Reply::default();
        };
        match fight.challenge_pointer(challenge) {
            Some(mark) => Reply { messages: vec![mark], close: false },
            None => Reply::default(),
        }
    }

    /// `Gf<cell>`: the team of the character is told `Gf<character>|<cell>` (the one who asked too). A character with no
    /// team (a spectator) shows nothing.
    pub(super) fn flag_cell(&self, cell: CellId, world: &World) -> Reply {
        let me = self.hero();
        let Some(fight) = self.fight.and_then(|id| world.fights.get(id)) else {
            return Reply::default();
        };
        if !fight.heroes.contains(&me) {
            return Reply::default();
        }
        let mark = ServerMessage::FighterPointed { fighter: me, cell: cell.0 };
        for hero in fight.team_heroes(fight.team_of_hero(me)) {
            if hero != me {
                world.presence.send_to_character(hero, mark.clone());
            }
        }
        Reply { messages: vec![mark], close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::Challenge;
    use crate::session::test_support::*;
    use std::sync::mpsc::Receiver;

    fn duel() -> (Realm, Vec<Session>, Vec<Receiver<ServerMessage>>) {
        let (mut realm, _, _) = walking();
        realm.characters = Characters::parse("conta:Bow:2:0:5:-1:-1:-1\nconta:Belle:2:0:5:-1:-1:-1\n").unwrap();
        let (mut sessions, mut rxs) = (Vec::new(), Vec::new());
        for id in 1..=2 {
            let (tx, rx) = std::sync::mpsc::channel();
            realm.presence.open(id as u64, tx);
            let mut s = log_in_as(&mut realm, id as u64, id);
            realm.handle(&mut s, "GI");
            sessions.push(s);
            rxs.push(rx);
        }
        realm.handle(&mut sessions[0], "GA9002");
        realm.handle(&mut sessions[1], "GA9011");
        rxs.iter().for_each(|rx| while rx.try_recv().is_ok() {});
        (realm, sessions, rxs)
    }

    #[test]
    fn the_target_of_a_challenge_is_pointed_out_to_the_one_who_asks() {
        let (mut realm, mut s, _rx) = duel();
        assert!(realm.handle(&mut s[0], "Gdi7").messages.is_empty(), "no such challenge");
        let fight = realm.fights.get_mut(s[0].fight.unwrap()).unwrap();
        let mut c = Challenge::new(7, 10, 10);
        c.target = Some(2);
        fight.challenges.list.push(c);
        let cell = fight.cell_of(2);
        assert_eq!(
            realm.handle(&mut s[0], "Gdi7").messages,
            vec![ServerMessage::FighterPointed { fighter: 2, cell: cell as u16 }]
        );
        let fight = realm.fights.get_mut(s[0].fight.unwrap()).unwrap();
        fight.challenges.list[0].target = None;
        assert!(realm.handle(&mut s[0], "Gdi7").messages.is_empty(), "no target to point at");
    }

    #[test]
    fn the_challenge_target_means_nothing_outside_a_fight() {
        let (mut realm, mut s, _rx) = duel();
        let mut idle = log_in_as(&mut realm, 9, 1);
        idle.fight = None;
        assert!(realm.handle(&mut idle, "Gdi7").messages.is_empty());
        let _ = &mut s;
    }

    #[test]
    fn a_flag_goes_to_the_team_and_not_to_the_other_side() {
        let (mut realm, mut s, rx) = duel();
        let answer = realm.handle(&mut s[0], "Gf321").messages;
        assert_eq!(answer, vec![ServerMessage::FighterPointed { fighter: 1, cell: 321 }]);
        assert!(rx[1].try_iter().next().is_none(), "the other team hears nothing");
        let mut idle = log_in_as(&mut realm, 9, 1);
        idle.fight = None;
        assert!(realm.handle(&mut idle, "Gf321").messages.is_empty(), "outside a fight");
    }
}
