//! Quest book of one character (spec 41 §26): `QL` lists the quests the character has, `QS` says the step.

use super::*;

impl Session {
    /// `QL`: the quests of the chosen character. An empty book is `QL+`. Nothing before a character is chosen.
    pub(super) fn quest_list(&self, world: &World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        Reply { messages: vec![ServerMessage::QuestList(world.quest_books.entries(id))], close: false }
    }

    /// `QS<quest>`: where the chosen character is in that quest. No answer when the character does not have it.
    pub(super) fn quest_status(&self, quest: u32, world: &World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        match world.quest_books.status(id, quest) {
            Some(status) => Reply { messages: vec![ServerMessage::QuestStatus(status)], close: false },
            None => Reply::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::quests::{Objective, ObjectiveKind, Quest, QuestProgress, Reward, RewardItem, Step};
    use crate::session::test_support::*;
    use std::collections::BTreeSet;

    /// The synthetic quest of spec 41 §26, with the invented reward on step 11.
    fn sample() -> Quest {
        Quest {
            id: 1,
            account: false,
            repeatable: false,
            order: None,
            steps: vec![
                Step {
                    id: 10,
                    objectives: vec![
                        Objective { id: 100, kind: ObjectiveKind::Later },
                        Objective { id: 101, kind: ObjectiveKind::Later },
                    ],
                    previous: None,
                    next: Some(11),
                    question: None,
                    reward: Reward::default(),
                },
                Step {
                    id: 11,
                    objectives: vec![Objective { id: 102, kind: ObjectiveKind::Later }],
                    previous: Some(10),
                    next: None,
                    question: Some(500),
                    reward: Reward { xp: 40, kamas: 10, items: vec![RewardItem { model: 700, quantity: 1 }] },
                },
            ],
        }
    }

    fn wrote(reply: &Reply) -> String {
        assert_eq!(reply.messages.len(), 1, "{:?}", reply.messages);
        reply.messages[0].write()
    }

    #[test]
    fn the_quest_book_answers_ql_and_qs() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\nconta:Belle:2:0:1:-1:-1:-1\n");
        let mut bow = enter(&mut realm);
        let bow_id = realm.characters.named("Bow").expect("Bow").id;

        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+");
        assert!(realm.handle(&mut bow, "QS1").messages.is_empty(), "a quest the character lacks stays quiet");

        let mut bare = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut bare, &format!("AT{ticket}"));
        assert!(realm.handle(&mut bare, "QL").messages.is_empty(), "no character chosen yet");

        realm.quest_books.table_mut().insert(sample()).expect("quest");
        realm.quest_books.set(bow_id, 1, QuestProgress { step: 10, done: BTreeSet::from([100]), finished: false });
        realm.quest_books.set(bow_id, 9, QuestProgress { step: 1, done: BTreeSet::new(), finished: false });

        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");
        assert!(realm.handle(&mut bow, "QS9").messages.is_empty(), "a quest the table lacks stays quiet");
        assert!(realm.handle(&mut bow, "QS2").messages.is_empty());

        let mut belle = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut belle, &format!("AT{ticket}"));
        let belle_id = realm.characters.named("Belle").expect("Belle").id;
        realm.handle(&mut belle, &format!("AS{}", belle_id.0));
        assert_eq!(wrote(&realm.handle(&mut belle, "QL")), "QL+", "the other character of the account has no quest");

        realm.quest_books.set(bow_id, 1, QuestProgress { step: 11, done: BTreeSet::from([102]), finished: true });
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|11|102,1|10||500");
    }

    #[test]
    fn the_quest_book_comes_back_after_a_restart() {
        let (characters, store) = crate::persist::testing::stored("conta:Bow:2:0:1:-1:-1:-1\n");
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        realm.characters = characters;
        let mut bow = enter(&mut realm);
        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        realm.quest_books.table_mut().insert(sample()).expect("quest");
        realm.quest_books.set(bow_id, 1, QuestProgress { step: 10, done: BTreeSet::from([100]), finished: false });
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");

        {
            let banks = realm.banks.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            crate::persist::save_parts(
                &realm.characters,
                &realm.places,
                &realm.gathering.jobs,
                &realm.inventories,
                &banks,
                &realm.known_zaaps,
                &realm.quest_books,
            )
            .unwrap();
        }

        let loaded = crate::persist::load(store).unwrap();
        let mut again = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        again.characters = loaded.characters;
        again.quest_books = loaded.quest_books;
        again.quest_books.table_mut().insert(sample()).expect("quest");
        let mut bow = enter(&mut again);
        assert_eq!(wrote(&again.handle(&mut bow, "QL")), "QL+1;0;;0;0");
        assert_eq!(wrote(&again.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");
    }

    #[test]
    fn an_answer_starts_the_quest_on_its_first_step() {
        let (mut realm, mut bow) = talking();
        realm.dialogs = Dialogs::parse("N7001:9001\nQ9001::9101;9102\nR9101:M1\nR9102:M9\n").unwrap();
        realm.quest_books.table_mut().insert(sample()).expect("quest");

        realm.handle(&mut bow, "DC-1");
        let started = realm.handle(&mut bow, "DR9001|9101").messages;
        assert_eq!(
            started,
            vec![ServerMessage::Info { code: "054".into(), params: Some("1".into()) }, ServerMessage::DialogEnded,]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,0;101,0||11");

        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR9001|9101").messages,
            vec![ServerMessage::DialogEnded],
            "already started: no notice, the step stays"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,0;101,0||11");

        realm.handle(&mut bow, "DC-1");
        assert_eq!(realm.handle(&mut bow, "DR9001|9102").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;0;;0;0", "a quest the table lacks is not added");
    }

    #[test]
    fn talking_to_the_npc_marks_the_objective() {
        let (mut realm, mut bow) = talking();
        let mut quest = sample();
        quest.steps[0].objectives[0].kind = ObjectiveKind::Talk(7001);
        realm.quest_books.table_mut().insert(quest).expect("quest");
        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 1), Some(10));

        assert_eq!(realm.handle(&mut bow, "DC-2").messages, vec![ServerMessage::DialogRefused]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,0;101,0||11");

        let speech =
            ServerMessage::DialogQuestion { question: 9001, params: vec!["5".into()], answers: vec![9101, 9102, 9103] };
        assert_eq!(
            realm.handle(&mut bow, "DC-1").messages,
            vec![
                ServerMessage::DialogStarted(-1),
                speech.clone(),
                ServerMessage::Info { code: "055".into(), params: Some("1".into()) },
            ]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");

        assert!(realm.handle(&mut bow, "DV").messages.is_empty());
        assert_eq!(realm.handle(&mut bow, "DC-1").messages, vec![ServerMessage::DialogStarted(-1), speech]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");
    }
}
