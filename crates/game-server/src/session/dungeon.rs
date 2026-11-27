//! The door keeper of a dungeon (spec 50 §2): the answers its question offers, and the key or the keychain it takes
//! before the character goes in.

use super::*;
use crate::dungeons::{keychain_without, Entrance, KEYCHAIN_MODEL};

impl Session {
    fn owner_name(&self, world: &World) -> Option<String> {
        self.selected.and_then(|id| world.characters.get(id)).map(|c| c.name.clone())
    }

    /// The answers the question of the dungeon offers this character now: the key's when it carries the key, the
    /// keychain's when its keychain keeps it.
    fn keeper_offered(&self, entrance: &Entrance, world: &World) -> Vec<u32> {
        let Some(owner) = self.owner_name(world) else {
            return Vec::new();
        };
        let items = world.inventories.of(&owner);
        let has_key = items.iter().any(|i| i.model == entrance.key && i.quantity >= 1);
        let keychain = items.iter().find(|i| i.model == KEYCHAIN_MODEL).map(|i| i.effects.clone());
        entrance.answers(has_key, keychain.as_deref())
    }

    /// The question of the dungeon when the table of dialogs has none of that number: no parameters, and the answers
    /// are set after.
    pub(super) fn keeper_question(&self, question: u32) -> Option<ServerMessage> {
        self.keeper.filter(|k| k.question == question).map(|_| ServerMessage::DialogQuestion {
            question,
            params: Vec::new(),
            answers: Vec::new(),
        })
    }

    /// Puts the calculated answers on the question of the dungeon, whichever way it came (spec 50 §2, rule 1).
    pub(super) fn keeper_answers(&self, shown: &mut ServerMessage, question: u32, world: &World) {
        let Some(entrance) = self.keeper.filter(|k| k.question == question) else {
            return;
        };
        if let ServerMessage::DialogQuestion { answers, .. } = shown {
            *answers = self.keeper_offered(&entrance, world);
        }
    }

    /// The dungeon an answer belongs to: the keeper's, when the question is its question and the answer is one of the
    /// two it offers now.
    pub(super) fn keeper_answer(&self, question: u32, answer: u32, world: &World) -> Option<Entrance> {
        let entrance = self.keeper.filter(|k| k.question == question)?;
        self.keeper_offered(&entrance, world).contains(&answer).then_some(entrance)
    }

    /// The answer of the key or of the keychain: it takes the key (1 of the item, or the key out of the keychain) and,
    /// when it took it, the character goes to the first room; the dialog ends in every case (spec 50 §2, rules 2 to 4).
    pub(super) fn dungeon_enter(&mut self, entrance: Entrance, answer: u32, world: &mut World) -> Reply {
        let mut messages = Vec::new();
        let taken = if answer == entrance.key_answer {
            let has = self.owner_name(world).is_some_and(|owner| {
                world.inventories.of(&owner).iter().any(|i| i.model == entrance.key && i.quantity >= 1)
            });
            if has {
                messages.extend(self.dialog_items(entrance.key, -1, world));
            }
            has
        } else {
            self.use_keychain(entrance.key, world, &mut messages)
        };
        self.keeper = None;
        if !taken {
            return self.dialog_next(None, messages, world);
        }
        let mut reply = self.dialog_teleport(entrance.map, entrance.cell, world);
        messages.append(&mut reply.messages);
        reply.messages = messages;
        reply
    }

    /// Takes `key` out of the keychain of the character; true when it was there. The keychain is sent again.
    fn use_keychain(&mut self, key: u32, world: &mut World, messages: &mut Vec<ServerMessage>) -> bool {
        let Some(owner) = self.owner_name(world) else {
            return false;
        };
        let Some(chain) = world.inventories.of(&owner).into_iter().find(|i| i.model == KEYCHAIN_MODEL) else {
            return false;
        };
        let Some(without) = keychain_without(&chain.effects, key) else {
            return false;
        };
        if let Some(item) = world.inventories.set_effects(&owner, chain.id, &without) {
            messages.push(ServerMessage::ItemsChanged(vec![item]));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemTable;
    use crate::session::dialog::im_message;
    use crate::session::test_support::*;

    const KEY: u32 = 9400;

    /// Bow in front of a door keeper (model 7004, actor -1) of the standard form: question 9301, key answer 9311,
    /// keychain answer 9312, first room at map 1002 cell 300. The table of dialogs lists other answers for the question,
    /// which the game does not use.
    fn keeper(direct: bool) -> (Realm, Session) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.npcs = Npcs::parse("1001:250:2:7004:7104:100:0:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse("N7004:9201\nQ9201::9202\nR9202:P9301\nQ9301:7:9500;9501\n").unwrap();
        let text = format!("E7004:9301:{KEY}:9311:9312:1002:300:{}\n", u8::from(direct));
        realm.dungeons = crate::dungeons::Dungeons::parse(&text).unwrap();
        realm.items = ItemTable::parse(&format!("{KEY}:10:1:1:40::\n{KEYCHAIN_MODEL}:10:1:1:40::\n")).unwrap();
        let s = enter(&mut realm);
        (realm, s)
    }

    fn question_answers(messages: &[ServerMessage]) -> Vec<u32> {
        messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::DialogQuestion { answers, .. } => Some(answers.clone()),
                _ => None,
            })
            .expect("a question is shown")
    }

    fn hex_entry(key: u32) -> String {
        format!("32e###{key:x}")
    }

    #[test]
    fn the_standard_keeper_opens_on_its_question_with_the_answers_the_character_can_use() {
        let (mut realm, mut s) = keeper(true);
        let opened = realm.handle(&mut s, "DC-1").messages;
        assert_eq!(question_answers(&opened), Vec::<u32>::new(), "no key, no keychain");
        realm.handle(&mut s, "DV");
        realm.inventories.add("Bow", KEY, 1, "");
        assert_eq!(question_answers(&realm.handle(&mut s, "DC-1").messages), vec![9311]);
        realm.handle(&mut s, "DV");
        realm.inventories.add("Bow", KEYCHAIN_MODEL, 1, &hex_entry(KEY));
        assert_eq!(question_answers(&realm.handle(&mut s, "DC-1").messages), vec![9311, 9312]);
        realm.handle(&mut s, "DV");
        realm.inventories.take("Bow", realm.inventories.of("Bow")[0].id, 1);
        assert_eq!(question_answers(&realm.handle(&mut s, "DC-1").messages), vec![9312], "the keychain alone");
        let shown = realm.handle(&mut s, "DV");
        assert_eq!(shown, Reply::default());
        realm.inventories.set_effects("Bow", realm.inventories.of("Bow")[0].id, &hex_entry(KEY + 1));
        assert_eq!(question_answers(&realm.handle(&mut s, "DC-1").messages), Vec::<u32>::new(), "another key");
    }

    #[test]
    fn the_key_answer_takes_one_key_ends_the_dialog_and_goes_to_the_first_room() {
        let (mut realm, mut s) = keeper(true);
        realm.inventories.add("Bow", KEY, 2, "");
        realm.handle(&mut s, "DC-1");
        let done = realm.handle(&mut s, "DR9301|9311").messages;
        assert!(done.contains(&im_message("022", Some(format!("1~{KEY}")))), "{done:?}");
        assert!(done.contains(&ServerMessage::DialogEnded), "{done:?}");
        assert!(done.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 1002)), "{done:?}");
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 1, "one key is left");
        let id = realm.characters.named("Bow").unwrap().id;
        assert_eq!(realm.place_of(id.0), Some((1002, 300)));
    }

    #[test]
    fn the_keychain_answer_takes_the_key_out_of_the_keychain_only() {
        let (mut realm, mut s) = keeper(true);
        let both = format!("{},{}", hex_entry(KEY), hex_entry(KEY + 1));
        realm.inventories.add("Bow", KEYCHAIN_MODEL, 1, &both);
        realm.inventories.add("Bow", KEY, 1, "");
        realm.handle(&mut s, "DC-1");
        let done = realm.handle(&mut s, "DR9301|9312").messages;
        let chain = realm.inventories.of("Bow").into_iter().find(|i| i.model == KEYCHAIN_MODEL).unwrap();
        assert_eq!(chain.effects, hex_entry(KEY + 1), "the other key stays");
        assert!(done.contains(&ServerMessage::ItemsChanged(vec![chain])), "{done:?}");
        assert!(realm.inventories.of("Bow").iter().any(|i| i.model == KEY), "the key item is not touched");
        assert!(done.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 1002)), "{done:?}");
    }

    #[test]
    fn an_answer_the_character_cannot_use_only_ends_the_dialog() {
        let (mut realm, mut s) = keeper(true);
        realm.handle(&mut s, "DC-1");
        let done = realm.handle(&mut s, "DR9301|9311").messages;
        assert_eq!(done, vec![ServerMessage::DialogEnded]);
        realm.handle(&mut s, "DC-1");
        assert_eq!(realm.handle(&mut s, "DR9301|9312").messages, vec![ServerMessage::DialogEnded], "no keychain");
        realm.handle(&mut s, "DC-1");
        assert_eq!(realm.handle(&mut s, "DR9301|9500").messages, vec![ServerMessage::DialogEnded], "a table answer");
        let id = realm.characters.named("Bow").unwrap().id;
        assert_ne!(realm.place_of(id.0).map(|p| p.0), Some(1002));
    }

    #[test]
    fn a_keeper_with_an_opening_question_gets_the_answers_on_the_question_of_the_dungeon() {
        let (mut realm, mut s) = keeper(false);
        realm.inventories.add("Bow", KEY, 1, "");
        let opened = realm.handle(&mut s, "DC-1").messages;
        assert!(opened.contains(&ServerMessage::DialogQuestion {
            question: 9201,
            params: vec![],
            answers: vec![9202]
        }));
        let next = realm.handle(&mut s, "DR9201|9202").messages;
        assert_eq!(
            next,
            vec![ServerMessage::DialogQuestion { question: 9301, params: vec!["7".into()], answers: vec![9311] }]
        );
        let done = realm.handle(&mut s, "DR9301|9311").messages;
        assert!(done.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 1002)), "{done:?}");
        assert!(realm.inventories.of("Bow").is_empty(), "the key is taken");
    }
}

#[cfg(test)]
mod room_tests {
    use super::*;
    use crate::dungeons::Dungeons;
    use crate::maps::MapIndex;
    use crate::session::test_support::*;

    /// Bow fights the group of the synthetic map, which is a room of a dungeon (`room` is true) leading to map 1002 cell
    /// 77; the fight ends with the monsters dead (`won`) or with the character dead. Returns the realm, the character and
    /// the messages of the end.
    fn fight_in_room(room: bool, won: bool) -> (Realm, retro_protocol::ids::CharacterId, Vec<ServerMessage>) {
        let (mut realm, grid, from, group) = group_realm();
        let map = realm.start.0;
        realm.maps = MapIndex::with(&[(1001, "synthetic", "ab"), (1002, "synthetic", "")]);
        realm.maps.set_grid(1001, grid.clone());
        if room {
            realm.dungeons = Dungeons::parse(&format!("S{map}:1002:77\n")).unwrap();
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut s = log_in(&mut realm, 1);
        realm.handle(&mut s, "GI");
        let id = realm.characters.named("Bow").unwrap().id;
        realm.handle(&mut s, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s, "GKK1");
        let fight = realm.fights.get_mut(s.fight.expect("the fight goes on")).expect("the fight goes on");
        let me = fight.heroes[0];
        for f in fight.fighters.iter_mut() {
            if (f.id == me) != won {
                f.life = 0;
            }
        }
        let ended = realm.handle(&mut s, "Gt").messages;
        (realm, id, ended)
    }

    #[test]
    fn the_winner_of_a_fight_in_a_room_is_taken_to_the_next_room() {
        let (realm, id, ended) = fight_in_room(true, true);
        assert!(ended.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 1002)), "{ended:?}");
        assert_eq!(realm.place_of(id.0), Some((1002, 77)));
    }

    #[test]
    fn a_win_outside_a_room_or_a_loss_inside_one_does_not_move_to_the_next_room() {
        let (realm, id, ended) = fight_in_room(false, true);
        assert!(!ended.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 1002)), "{ended:?}");
        assert_eq!(realm.place_of(id.0).map(|p| p.0), Some(realm.start.0));
        let (realm, id, ended) = fight_in_room(true, false);
        assert!(!ended.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 1002)), "{ended:?}");
        assert_eq!(realm.place_of(id.0).map(|p| p.0), Some(realm.start.0), "the loser stays or goes to its save point");
    }
}
