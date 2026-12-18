//! The wedding (spec 41 §35): `GA618<answer>` and `GA619` are the answers of the two who stand before the priest, the groom
//! on cell 282 and the bride on cell 297 of the map. The priest's own dialog (who asks for the wedding) is not ported: the
//! answers work for any two characters standing on those cells.

use super::*;
use crate::session::dialog::im_message;
use retro_game::texts;
use retro_protocol::map::ChatMessage;

/// The cell of the groom and the cell of the bride.
const GROOM_CELL: i32 = 282;
const BRIDE_CELL: i32 = 297;
/// The kind of the action that asks the other one to answer (`GA;617`).
const ASK_ACTION: i32 = 617;

impl Session {
    /// The character that stands on `cell` of `map`.
    fn standing_on(&self, world: &World, map: u32, cell: i32) -> Option<CharacterId> {
        world
            .presence
            .playing()
            .into_iter()
            .find(|(_, id, _, on)| *on == map && world.presence.cell_on_map(map, *id) == Some(cell))
            .map(|(_, id, _, _)| id)
    }

    fn say_on_map(&self, world: &World, map: u32, id: i64, name: &str, text: &str) {
        let chat =
            ChatMessage { channel: String::new(), id, name: name.to_owned(), text: text.to_owned(), extra: vec![] };
        world.presence.send_to_map(map, None, ServerMessage::Chat(chat));
    }

    /// `GA618<answer>` (yes) and `GA619` (no): the character says its answer on the map. With the two standing on the
    /// cells and both having said yes they marry (the priest says so); with one yes the priest asks the other one
    /// (`GA;617`), unless one is already married (the map is told); a no ends the wedding (`Im048` with both names).
    pub(super) fn wedding_answer(&mut self, yes: bool, world: &mut World) -> Reply {
        let (Some(me), Some((map, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        let Some(name) = world.characters.get(me).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        world.presence.marriages.answer(me.0, yes);
        let said = if yes { texts::wedding_says_yes() } else { texts::wedding_says_no() };
        self.say_on_map(world, map, me.0, &name, said);
        let (Some(groom), Some(bride)) =
            (self.standing_on(world, map, GROOM_CELL), self.standing_on(world, map, BRIDE_CELL))
        else {
            return Reply::default();
        };
        let (groom_name, bride_name) = match (world.characters.get(groom), world.characters.get(bride)) {
            (Some(g), Some(b)) if g.gender == 0 && b.gender == 1 => (g.name.clone(), b.name.clone()),
            _ => return Reply::default(),
        };
        let priest = texts::wedding_priest_name();
        if !yes {
            world.presence.marriages.clear(groom.0, bride.0);
            let notice = im_message("048", Some(format!("{groom_name}~{bride_name}")));
            world.presence.send_to_map(map, None, notice);
            return Reply::default();
        }
        let marriages = &world.presence.marriages;
        if marriages.said_yes(groom.0) && marriages.said_yes(bride.0) {
            world.presence.marriages.wed(groom.0, bride.0);
            crate::persist::save_marriages(world);
            self.say_on_map(world, map, -1, priest, texts::wedding_priest_done());
            return Reply::default();
        }
        for (who, who_name) in [(groom, &groom_name), (bride, &bride_name)] {
            if world.presence.marriages.spouse_of(who.0).is_some() {
                let notice = ServerMessage::ServerNotice(format!(
                    "<font color='#B9121B'>{}</font>",
                    texts::wedding_already_married(who_name)
                ));
                world.presence.send_to_map(map, None, notice);
                return Reply::default();
            }
        }
        self.say_on_map(world, map, -1, priest, texts::wedding_priest_asks());
        let (asked, other) = if me == groom { (bride, groom) } else { (groom, bride) };
        let ask = ServerMessage::GameAction {
            action: None,
            kind: ASK_ACTION,
            fields: vec![asked.0.to_string(), format!("{},{},-1", asked.0, other.0)],
        };
        world.presence.send_to_player(asked, ask);
        Reply::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;
    use std::sync::mpsc::Receiver;

    /// Bow (1, a man) on cell 282 and Belle (2, a woman) on cell 297 of map 10294, each with a connection.
    fn couple() -> (Realm, [Session; 2], [Receiver<ServerMessage>; 2]) {
        let mut realm = Realm::new(
            "conta:Bow:2:0:7:-1:-1:-1:10294:282\nconta:Belle:2:1:7:-1:-1:-1:10294:297\nconta:Ann:2:1:7:-1:-1:-1:10294:100\n",
        );
        realm.maps = MapIndex::with(&[(10294, "synthetic", "ab")]);
        let (mut sessions, mut rxs) = (Vec::new(), Vec::new());
        for id in 1..=2 {
            let (tx, rx) = std::sync::mpsc::channel();
            realm.presence.open(id as u64, tx);
            let mut s = log_in_as(&mut realm, id as u64, id);
            realm.handle(&mut s, "GI");
            sessions.push(s);
            rxs.push(rx);
        }
        rxs.iter().for_each(|rx| while rx.try_recv().is_ok() {});
        let [a, b] = <[Session; 2]>::try_from(sessions).ok().unwrap();
        let [x, y] = <[Receiver<ServerMessage>; 2]>::try_from(rxs).ok().unwrap();
        (realm, [a, b], [x, y])
    }

    fn said(rx: &Receiver<ServerMessage>) -> Vec<String> {
        rx.try_iter()
            .filter_map(|m| match m {
                ServerMessage::Chat(c) => Some(format!("{}:{}", c.name, c.text)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_yes_is_said_on_the_map_and_the_priest_asks_the_other_one() {
        let (mut realm, mut s, rx) = couple();
        assert!(realm.handle(&mut s[0], "GA6181").messages.is_empty());
        assert_eq!(
            said(&rx[1]),
            vec![format!("Bow:{}", texts::wedding_says_yes()), format!("Sacerdote:{}", texts::wedding_priest_asks())]
        );
        // the bride (the one asked) is sent GA;617 with both ids
        let asked = rx[1].try_iter().count();
        assert_eq!(asked, 0, "already read");
        assert!(realm.presence.marriages.said_yes(1) && !realm.presence.marriages.said_yes(2));
    }

    #[test]
    fn the_ask_goes_to_the_other_one_as_the_game_has_it() {
        let (mut realm, mut s, rx) = couple();
        realm.handle(&mut s[0], "GA6181");
        let asks: Vec<String> =
            rx[1].try_iter().filter(|m| matches!(m, ServerMessage::GameAction { .. })).map(|m| m.write()).collect();
        assert_eq!(asks, vec!["GA;617;2;2,1,-1".to_owned()]);
    }

    #[test]
    fn two_yes_make_the_marriage_and_clear_the_answers() {
        let (mut realm, mut s, rx) = couple();
        realm.handle(&mut s[0], "GA6181");
        realm.handle(&mut s[1], "GA6181");
        assert_eq!(realm.presence.marriages.spouse_of(1), Some(2));
        assert_eq!(realm.presence.marriages.spouse_of(2), Some(1));
        assert!(!realm.presence.marriages.said_yes(1));
        assert!(said(&rx[0]).contains(&format!("Sacerdote:{}", texts::wedding_priest_done())));
    }

    #[test]
    fn a_no_ends_the_wedding_and_tells_the_map_with_both_names() {
        let (mut realm, mut s, rx) = couple();
        realm.handle(&mut s[0], "GA6181");
        rx[0].try_iter().count();
        realm.handle(&mut s[1], "GA619");
        assert!(!realm.presence.marriages.said_yes(1), "the answers are cleared");
        assert_eq!(realm.presence.marriages.spouse_of(1), None);
        let heard: Vec<ServerMessage> = rx[0].try_iter().collect();
        assert!(heard.contains(&info("048", "Bow~Belle")), "{heard:?}");
    }

    #[test]
    fn a_married_one_cannot_marry_again() {
        let (mut realm, mut s, rx) = couple();
        realm.presence.marriages.wed(2, 3);
        realm.handle(&mut s[0], "GA6181");
        let heard: Vec<ServerMessage> = rx[1].try_iter().collect();
        assert!(
            heard.iter().any(
                |m| matches!(m, ServerMessage::ServerNotice(t) if t.contains(&texts::wedding_already_married("Belle")))
            ),
            "{heard:?}"
        );
        assert!(!heard.iter().any(|m| matches!(m, ServerMessage::GameAction { .. })), "nobody is asked");
        assert_eq!(realm.presence.marriages.spouse_of(1), None);
    }

    #[test]
    fn nobody_on_the_cells_means_only_the_answer_is_said() {
        let (mut realm, mut s, rx) = couple();
        realm.handle(&mut s[0], "GA6181");
        rx[0].try_iter().count();
        // Belle leaves the game: the cell of the bride is empty
        realm.presence.close(2);
        assert!(realm.handle(&mut s[0], "GA6181").messages.is_empty());
        assert_eq!(said(&rx[0]), vec![format!("Bow:{}", texts::wedding_says_yes())]);
    }

    #[test]
    fn the_marriage_survives_a_restart_and_its_end_is_kept_too() {
        let (mut realm, mut s, _rx) = couple();
        let store = std::sync::Arc::new(store::Store::in_memory().unwrap());
        realm.characters = std::mem::take(&mut realm.characters).attach(store.clone());
        realm.handle(&mut s[0], "GA6181");
        realm.handle(&mut s[1], "GA6181");
        let mut loaded = crate::persist::testing::reload(&store);
        assert_eq!((loaded.marriages.spouse_of(1), loaded.marriages.spouse_of(2)), (Some(2), Some(1)));
        assert!(!loaded.marriages.said_yes(1));
        // the end of the marriage is written the same way
        assert_eq!(realm.presence.marriages.end(1), Some(2));
        crate::persist::save_marriages(&world_of(&mut realm));
        loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.marriages.spouse_of(1), None);
    }
}
