//! The documents of the maps (spec 41, section 26): a walk that ends on a sign opens its document (`dCK`), the link of the
//! document starts a quest (`GA034`), and `dV` closes it.

use super::*;

/// The graphics whose object takes no skill and is used by arriving on its cell: the phoenix, the sign and the three
/// wanted boards (the sprites the reference gives the skill 0).
const NO_SKILL_GRAPHICS: [u32; 5] = [542, 1531, 1985, 1986, 1988];

impl Session {
    /// The walk ended on `cell` of `map`: a sign there opens its document. None when the cell holds no sign (or not an
    /// object of the skill 0), or the character is busy.
    pub(super) fn read_sign(&mut self, map: u32, cell: i32, world: &World) -> Option<ServerMessage> {
        let sign = world.maps.documents().sign_at(map, cell)?;
        let busy = self.fight.is_some() || self.talk.is_some() || self.shop.is_some() || self.craft.is_some();
        let on_cell = |&(c, graphic): &(i32, u32)| c == cell && NO_SKILL_GRAPHICS.contains(&graphic);
        if busy || !world.maps.interactive_cells(map).iter().any(on_cell) {
            return None;
        }
        self.document = Some(sign.document);
        Some(ServerMessage::DocumentOpen { id: sign.document, date: sign.date.clone() })
    }

    /// `dV`: the document is closed (the answer is `dV`, as the game sends it).
    pub(super) fn document_close(&mut self) -> Reply {
        self.document = None;
        Reply { messages: vec![ServerMessage::DocumentClosed], close: false }
    }

    /// `GA034<quest>`: the link of the open document asks to start the quest. It starts only when the document that is
    /// open can start it, as the pack lists, and the character is old enough; the reading ends either way. Nothing else
    /// is answered (the notice of a started quest, `Im054`).
    pub(super) fn document_quest(&mut self, quest: u32, world: &mut World) -> Reply {
        let Some(document) = self.document.take() else {
            return Reply::default();
        };
        if !world.maps.documents().starts(document, quest) {
            return Reply::default();
        }
        Reply { messages: self.dialog_begin_quest(quest, world), close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::documents::Documents;
    use crate::session::test_support::*;

    /// A realm where Bow has walked onto a sign of the document 70 (which can start quest 34, and 30 for the document
    /// 63): the walk is acknowledged and the document is open.
    fn at_sign() -> (Realm, Session) {
        let (mut realm, grid, from) = walking();
        let map = realm.start.0;
        let (_, sign, _) = neighbours(&grid, from).into_iter().find(|n| n.2).unwrap();
        realm.maps.set_interactive(map, vec![(sign, 1531)]);
        let text = format!("placa:{map}:{sign}:70:0706251122\nmissao:34:70\nmissao:30:63\n");
        realm.maps = realm.maps.clone().with_documents(Documents::parse(&text).unwrap());
        for wanted in crate::quests::wanted() {
            realm.quest_books.table_mut().insert(wanted).expect("quest");
        }
        let mut s = enter(&mut realm);
        let walk = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, sign)).write());
        let [ServerMessage::Movement { action, .. }] = &walk.messages[..] else { panic!("{walk:?}") };
        let ended = realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write());
        assert_eq!(ended.messages, vec![ServerMessage::DocumentOpen { id: 70, date: "0706251122".into() }]);
        (realm, s)
    }

    #[test]
    fn the_link_of_the_open_document_starts_its_quest_once() {
        let (mut realm, mut s) = at_sign();
        let started = realm.handle(&mut s, "GA03434").messages;
        assert_eq!(started, vec![ServerMessage::Info { code: "054".into(), params: Some("34".into()) }]);
        assert!(realm.quest_books.step_of(CharacterId(1), 34).is_some());
        assert_eq!(realm.handle(&mut s, "GA03434"), Reply::default(), "the reading ended with the link");
    }

    #[test]
    fn a_link_to_a_quest_the_document_does_not_start_changes_nothing() {
        let (mut realm, mut s) = at_sign();
        assert_eq!(realm.handle(&mut s, "GA03430"), Reply::default());
        assert_eq!(realm.handle(&mut s, "GA03434"), Reply::default(), "the reading ended with the wrong link");
        assert!(realm.quest_books.step_of(CharacterId(1), 34).is_none());
        assert!(realm.quest_books.step_of(CharacterId(1), 30).is_none());
    }

    #[test]
    fn closing_the_document_ends_the_reading() {
        let (mut realm, mut s) = at_sign();
        assert_eq!(realm.handle(&mut s, "dV").messages, vec![ServerMessage::DocumentClosed]);
        assert_eq!(realm.handle(&mut s, "GA03434"), Reply::default());
        assert!(realm.quest_books.step_of(CharacterId(1), 34).is_none());
    }
}
