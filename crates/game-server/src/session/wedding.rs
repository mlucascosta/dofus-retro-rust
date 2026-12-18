//! The wedding (spec 41 §35): `GA618<answer>` and `GA619` are the answers of the two who stand before the priest, the groom
//! on cell 282 and the bride on cell 297 of the map. The priest's dialog (action `W`) opens the ceremony: with one man on
//! the groom's cell and one woman on the bride's, and neither married, both are held in place and the one who spoke to
//! the priest is asked. The answers also work with no priest, for any two characters standing on those cells. The
//! reference has no ring in the ceremony, so none is made. Action `D` is the divorce.

use super::*;
use crate::session::dialog::im_message;
use retro_game::texts;
use retro_protocol::map::ChatMessage;

/// The cell of the groom and the cell of the bride.
const GROOM_CELL: i32 = 282;
const BRIDE_CELL: i32 = 297;
/// The kind of the action that asks the other one to answer (`GA;617`).
const ASK_ACTION: i32 = 617;
/// What the priest takes for a divorce, in kamas.
const DIVORCE_PRICE: u64 = 50_000;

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

    /// The only character that stands on `cell` of `map`: none, or two or more, give nothing.
    fn alone_on(&self, world: &World, map: u32, cell: i32) -> Option<CharacterId> {
        let mut found = world
            .presence
            .playing()
            .into_iter()
            .filter(|(_, id, _, on)| *on == map && world.presence.cell_on_map(map, *id) == Some(cell))
            .map(|(_, id, _, _)| id);
        let first = found.next()?;
        found.next().is_none().then_some(first)
    }

    /// The priest asks `asked` to answer, unless one of the two is already married: then the map is told and both walk
    /// again.
    fn priest_request(&self, world: &mut World, map: u32, groom: CharacterId, bride: CharacterId, asked: CharacterId) {
        for who in [groom, bride] {
            if world.presence.marriages.spouse_of(who.0).is_some() {
                let name = world.characters.get(who).map(|c| c.name.clone()).unwrap_or_default();
                world.presence.marriages.clear(groom.0, bride.0);
                let notice = ServerMessage::ServerNotice(format!(
                    "<font color='#B9121B'>{}</font>",
                    texts::wedding_already_married(&name)
                ));
                world.presence.send_to_map(map, None, notice);
                return;
            }
        }
        self.say_on_map(world, map, -1, texts::wedding_priest_name(), texts::wedding_priest_asks());
        let other = if asked == groom { bride } else { groom };
        let ask = ServerMessage::GameAction {
            action: None,
            kind: ASK_ACTION,
            fields: vec![asked.0.to_string(), format!("{},{},-1", asked.0, other.0)],
        };
        world.presence.send_to_player(asked, ask);
    }

    /// The priest's dialog opens the ceremony (action 102 of the reference): one man alone on the groom's cell and one
    /// woman alone on the bride's. Both are held in place, then the priest asks the one who spoke to him. Anything else
    /// changes nothing.
    pub(super) fn wedding_open(&mut self, world: &mut World) {
        let (Some(me), Some((map, _))) = (self.selected, self.place) else {
            return;
        };
        let (Some(groom), Some(bride)) = (self.alone_on(world, map, GROOM_CELL), self.alone_on(world, map, BRIDE_CELL))
        else {
            return;
        };
        match (world.characters.get(groom), world.characters.get(bride)) {
            (Some(g), Some(b)) if g.gender == 0 && b.gender == 1 => {}
            _ => return,
        }
        world.presence.marriages.block(groom.0, bride.0);
        let asked = if me == bride { bride } else { groom };
        self.priest_request(world, map, groom, bride, asked);
    }

    /// The priest's divorce (action 103): 50 000 kamas, then both spouses are free and told (`Im047` with the name of
    /// the other). Without a spouse or the kamas nothing happens.
    pub(super) fn divorce(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some(me) = self.selected else {
            return vec![];
        };
        let rich = world.characters.get(me).is_some_and(|c| c.kamas >= DIVORCE_PRICE);
        let Some(ex) = world.presence.marriages.spouse_of(me.0).filter(|_| rich) else {
            return vec![];
        };
        let name_of = |world: &World, id: i64| world.characters.get(CharacterId(id)).map(|c| c.name.clone());
        let mut messages = self.dialog_kamas(-i64::try_from(DIVORCE_PRICE).unwrap_or(0), world);
        messages.push(im_message("047", name_of(world, ex)));
        world.presence.marriages.end(me.0);
        crate::persist::save_marriages(world);
        world.presence.send_to_player(CharacterId(ex), im_message("047", name_of(world, me.0)));
        messages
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
        let asked = if me == groom { bride } else { groom };
        self.priest_request(world, map, groom, bride, asked);
        Reply::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;
    use retro_protocol::client::ClientMessage;
    use retro_protocol::path::{Direction, Step};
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

    /// Bow stands before the priest and opens the ceremony.
    fn open_for(realm: &mut Realm, session: &mut Session) {
        let mut world = world_of(realm);
        session.wedding_open(&mut world);
    }

    #[test]
    fn the_priest_holds_the_two_and_asks_the_one_who_spoke() {
        let (mut realm, mut s, rx) = couple();
        open_for(&mut realm, &mut s[0]);
        assert!(realm.presence.marriages.is_blocked(1) && realm.presence.marriages.is_blocked(2));
        assert_eq!(said(&rx[0]), vec![format!("Sacerdote:{}", texts::wedding_priest_asks())]);
        let asked: Vec<ServerMessage> = rx[0].try_iter().collect();
        assert!(asked.is_empty(), "the groom asked, so the question goes to him only: {asked:?}");
    }

    #[test]
    fn the_held_cannot_walk_and_the_end_of_the_ceremony_frees_them() {
        let (mut realm, mut s, _rx) = couple();
        open_for(&mut realm, &mut s[0]);
        let step = Step { direction: Direction::new(1).unwrap(), cell: CellId(283) };
        let walk = ClientMessage::RequestMove(MovePath(vec![step])).write();
        assert_eq!(realm.handle(&mut s[0], &walk).messages, vec![ServerMessage::ActionRefused]);
        assert_eq!(realm.handle(&mut s[1], &walk).messages, vec![ServerMessage::ActionRefused], "the bride too");
        realm.handle(&mut s[0], "GA6181");
        realm.handle(&mut s[1], "GA619");
        assert!(!realm.presence.marriages.is_blocked(1) && !realm.presence.marriages.is_blocked(2));
        open_for(&mut realm, &mut s[0]);
        realm.handle(&mut s[0], "GA6181");
        realm.handle(&mut s[1], "GA6181");
        assert_eq!(realm.presence.marriages.spouse_of(1), Some(2));
        assert!(!realm.presence.marriages.is_blocked(2), "the wedding frees both");
    }

    #[test]
    fn the_priest_does_nothing_without_a_man_and_a_woman_alone_on_the_cells() {
        let (mut realm, mut s, _rx) = couple();
        realm.presence.close(2);
        open_for(&mut realm, &mut s[0]);
        assert!(!realm.presence.marriages.is_blocked(1), "the cell of the bride is empty");
    }

    #[test]
    fn the_priest_refuses_a_married_one_and_nobody_is_held() {
        let (mut realm, mut s, rx) = couple();
        realm.presence.marriages.wed(2, 3);
        open_for(&mut realm, &mut s[0]);
        assert!(!realm.presence.marriages.is_blocked(1) && !realm.presence.marriages.is_blocked(2));
        let heard: Vec<ServerMessage> = rx[0].try_iter().collect();
        assert!(heard.iter().any(|m| matches!(m, ServerMessage::ServerNotice(_))), "{heard:?}");
    }

    #[test]
    fn a_divorce_costs_50000_kamas_frees_both_and_is_kept() {
        let (mut realm, mut s, rx) = couple();
        let store = std::sync::Arc::new(store::Store::in_memory().unwrap());
        realm.characters = std::mem::take(&mut realm.characters).attach(store.clone());
        realm.presence.marriages.wed(1, 2);
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 49_999;
        assert!(divorce_of(&mut realm, &mut s[0]).is_empty(), "too poor: nothing happens");
        assert_eq!(realm.presence.marriages.spouse_of(1), Some(2));
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 50_001;
        let told = divorce_of(&mut realm, &mut s[0]);
        assert!(told.contains(&info("047", "Belle")), "{told:?}");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, 1);
        assert_eq!(realm.presence.marriages.spouse_of(2), None);
        let heard: Vec<ServerMessage> = rx[1].try_iter().collect();
        assert!(heard.contains(&info("047", "Bow")), "the former spouse is told: {heard:?}");
        crate::persist::save_marriages(&world_of(&mut realm));
        assert_eq!(crate::persist::testing::reload(&store).marriages.spouse_of(1), None);
    }

    fn divorce_of(realm: &mut Realm, session: &mut Session) -> Vec<ServerMessage> {
        let mut world = world_of(realm);
        session.divorce(&mut world)
    }
}
