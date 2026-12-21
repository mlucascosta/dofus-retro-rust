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
        let mut offered = entrance.answers(has_key, keychain.as_deref());
        offered.extend(self.keeper_leave(world));
        offered
    }

    /// The answers of the keeper on this map that only take the character away (the way back that the first keeper
    /// offers whatever the character carries).
    fn keeper_leave(&self, world: &World) -> Vec<u32> {
        match (self.keeper_model, self.place) {
            (Some(model), Some((map, _))) => world.dialogs.scripts.leave_answers(model, map),
            _ => Vec::new(),
        }
    }

    /// The NPC model to run the rule of `answer` of, when the answer is one of those that take the character away.
    pub(super) fn keeper_leaves_by(&self, question: u32, answer: u32, world: &World) -> Option<u32> {
        self.keeper.filter(|k| k.question == question)?;
        self.keeper_leave(world).contains(&answer).then_some(self.keeper_model).flatten()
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

    const KEY: u32 = 8545;

    /// Bow in front of a door keeper (model 886, map 10352 cell 255 in the pack, actor -1) with the real first-dungeon line of spec 50 §2: key 8545,
    /// question 3828, key answer 3359 and keychain answer 3358 (distinct here to test both paths; the pack line uses 3358 for both), first room at map 10360 cell 364. The keeper NPC model 886 is the
    /// real one (spec 50 §2, `npcs.txt:746`). The table of dialogs lists other answers for the question, which the game does not use.
    fn keeper(direct: bool) -> (Realm, Session) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        // map 10360 without a grid: only its id and the entry cell 364 are real (spec 50 §2)
        realm.maps = crate::maps::MapIndex::with(&[(1001, "synthetic", "ab"), (10360, "synthetic", "")]);
        realm.npcs = Npcs::parse("1001:250:2:886:7104:100:0:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse("N886:9201\nQ9201::9202\nR9202:P3828\nQ3828:7:9500;9501\n").unwrap();
        let text = format!("E886:3828:{KEY}:3359:3358:10360:364:{}\n", u8::from(direct));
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

    /// The rules of a keeper by map (`886|map:N`) read the map the character stands on now, not the one it stood on when
    /// the server started: the door keeper of the last room of the first dungeon asks the way out only there.
    #[test]
    fn a_rule_by_map_follows_the_live_place_of_the_character() {
        let (mut realm, mut s) = keeper(true);
        realm.places.lock().unwrap().insert(CharacterId(1), (1001, 250));
        realm.dialogs.scripts = crate::scripts::Scripts::parse("886|map:1001|0|ask:5000:5001\n").unwrap();
        let opened = realm.handle(&mut s, "DC-1").messages;
        assert!(
            opened.iter().any(|m| matches!(m, ServerMessage::DialogQuestion { question: 5000, .. })),
            "on map 1001 the rule asks its question: {opened:?}"
        );
        realm.handle(&mut s, "DV");
        realm.dialogs.scripts = crate::scripts::Scripts::parse("886|map:10364|0|ask:5000:5001\n").unwrap();
        let elsewhere = realm.handle(&mut s, "DC-1").messages;
        assert!(
            !elsewhere.iter().any(|m| matches!(m, ServerMessage::DialogQuestion { question: 5000, .. })),
            "on map 1001 a rule of 10364 does not apply: {elsewhere:?}"
        );
    }

    #[test]
    fn the_standard_keeper_opens_on_its_question_with_the_answers_the_character_can_use() {
        let (mut realm, mut s) = keeper(true);
        let opened = realm.handle(&mut s, "DC-1").messages;
        assert_eq!(question_answers(&opened), Vec::<u32>::new(), "no key, no keychain");
        realm.handle(&mut s, "DV");
        realm.inventories.add("Bow", KEY, 1, "");
        assert_eq!(question_answers(&realm.handle(&mut s, "DC-1").messages), vec![3359]);
        realm.handle(&mut s, "DV");
        realm.inventories.add("Bow", KEYCHAIN_MODEL, 1, &hex_entry(KEY));
        assert_eq!(question_answers(&realm.handle(&mut s, "DC-1").messages), vec![3359, 3358]);
        realm.handle(&mut s, "DV");
        realm.inventories.take("Bow", realm.inventories.of("Bow")[0].id, 1);
        assert_eq!(question_answers(&realm.handle(&mut s, "DC-1").messages), vec![3358], "the keychain alone");
        let shown = realm.handle(&mut s, "DV");
        assert_eq!(shown.messages, vec![ServerMessage::DialogEnded]);
        realm.inventories.set_effects("Bow", realm.inventories.of("Bow")[0].id, &hex_entry(KEY + 1));
        assert_eq!(question_answers(&realm.handle(&mut s, "DC-1").messages), Vec::<u32>::new(), "another key");
    }

    #[test]
    fn the_key_answer_takes_one_key_ends_the_dialog_and_goes_to_the_first_room() {
        let (mut realm, mut s) = keeper(true);
        realm.inventories.add("Bow", KEY, 2, "");
        realm.handle(&mut s, "DC-1");
        let done = realm.handle(&mut s, "DR3828|3359").messages;
        assert!(done.contains(&im_message("022", Some(format!("1~{KEY}")))), "{done:?}");
        assert!(done.contains(&ServerMessage::DialogEnded), "{done:?}");
        assert!(done.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 10360)), "{done:?}");
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 1, "one key is left");
        let id = realm.characters.named("Bow").unwrap().id;
        assert_eq!(realm.place_of(id.0), Some((10360, 364)));
    }

    #[test]
    fn the_keychain_answer_takes_the_key_out_of_the_keychain_only() {
        let (mut realm, mut s) = keeper(true);
        let both = format!("{},{}", hex_entry(KEY), hex_entry(KEY + 1));
        realm.inventories.add("Bow", KEYCHAIN_MODEL, 1, &both);
        realm.inventories.add("Bow", KEY, 1, "");
        realm.handle(&mut s, "DC-1");
        let done = realm.handle(&mut s, "DR3828|3358").messages;
        let chain = realm.inventories.of("Bow").into_iter().find(|i| i.model == KEYCHAIN_MODEL).unwrap();
        assert_eq!(chain.effects, hex_entry(KEY + 1), "the other key stays");
        assert!(done.contains(&ServerMessage::ItemsChanged(vec![chain])), "{done:?}");
        assert!(realm.inventories.of("Bow").iter().any(|i| i.model == KEY), "the key item is not touched");
        assert!(done.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 10360)), "{done:?}");
    }

    /// The first keeper offers the way back on its map whatever the character carries (a rule by map that only teleports):
    /// after the answers of the key, and it takes the character there without taking anything.
    #[test]
    fn the_way_back_is_always_offered_and_takes_the_character_there() {
        let (mut realm, mut s) = keeper(true);
        realm.dialogs.scripts = crate::scripts::Scripts::parse("886|map:1001|3500|tp:10360:300\n").unwrap();
        let id = realm.characters.named("Bow").unwrap().id;
        realm.places.lock().unwrap().insert(id, (1001, 250));
        assert_eq!(question_answers(&realm.handle(&mut s, "DC-1").messages), vec![3500], "no key: only the way back");
        realm.handle(&mut s, "DV");
        realm.inventories.add("Bow", KEY, 1, "");
        assert_eq!(question_answers(&realm.handle(&mut s, "DC-1").messages), vec![3359, 3500]);
        let left = realm.handle(&mut s, "DR3828|3500").messages;
        assert!(left.iter().any(|m| matches!(m, ServerMessage::MapData { map: MapId(10360), .. })), "{left:?}");
        assert_eq!(realm.place_of(id.0), Some((10360, 300)));
        assert_eq!(realm.inventories.of("Bow").iter().find(|i| i.model == KEY).map(|i| i.quantity), Some(1));
    }

    #[test]
    fn an_answer_the_character_cannot_use_only_ends_the_dialog() {
        let (mut realm, mut s) = keeper(true);
        realm.handle(&mut s, "DC-1");
        let done = realm.handle(&mut s, "DR3828|3359").messages;
        assert_eq!(done, vec![ServerMessage::DialogEnded]);
        realm.handle(&mut s, "DC-1");
        assert_eq!(realm.handle(&mut s, "DR3828|3358").messages, vec![ServerMessage::DialogEnded], "no keychain");
        realm.handle(&mut s, "DC-1");
        assert_eq!(realm.handle(&mut s, "DR3828|9500").messages, vec![ServerMessage::DialogEnded], "a table answer");
        let id = realm.characters.named("Bow").unwrap().id;
        assert_ne!(realm.place_of(id.0).map(|p| p.0), Some(10360));
    }

    #[test]
    fn without_the_key_the_character_stays_out_with_the_key_it_enters_and_the_key_is_spent() {
        let (mut realm, mut s) = keeper(true);
        let id = realm.characters.named("Bow").unwrap().id;
        // the keeper's question is shown with no answer (no key, no keychain)
        realm.handle(&mut s, "DC-1");
        // the key's answer without the key only ends the dialog: the character does not enter
        let refused = realm.handle(&mut s, "DR3828|3359").messages;
        assert_eq!(refused, vec![ServerMessage::DialogEnded]);
        assert_ne!(realm.place_of(id.0).map(|p| p.0), Some(10360), "no key, no entry");
        // with one key the same answer takes it and goes to the first room (spec 50 §2, rules 2 and 4)
        realm.inventories.add("Bow", KEY, 1, "");
        realm.handle(&mut s, "DC-1");
        let entered = realm.handle(&mut s, "DR3828|3359").messages;
        assert!(
            entered.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 10360)),
            "{entered:?}"
        );
        assert_eq!(realm.place_of(id.0), Some((10360, 364)));
        assert!(realm.inventories.of("Bow").is_empty(), "the key is spent");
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
            vec![ServerMessage::DialogQuestion { question: 3828, params: vec!["7".into()], answers: vec![3359] }]
        );
        let done = realm.handle(&mut s, "DR3828|3359").messages;
        assert!(done.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 10360)), "{done:?}");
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
        realm.maps = MapIndex::with(&[(1001, "synthetic", "ab"), (10360, "synthetic", "")]);
        realm.maps.set_grid(1001, grid.clone());
        if room {
            realm.dungeons = Dungeons::parse(&format!("S{map}:10360:364\n")).unwrap();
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
        assert!(ended.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 10360)), "{ended:?}");
        assert_eq!(realm.place_of(id.0), Some((10360, 364)));
    }

    /// Bow (already in the game) wins a fight against the fixed group on a room map with real spells: he walks to it,
    /// starts the fight, places, and brings both monsters down with the low-level spell. Returns the messages of the
    /// blow that ends the fight, which carry the move to the next room when the map is a room (spec 50 §3).
    fn win_room_fight(
        realm: &mut Realm,
        s: &mut Session,
        grid: &retro_game::grid::Grid,
        from: i32,
        group: i32,
    ) -> Vec<ServerMessage> {
        let walked = realm.handle(s, &format!("GA001{}", walk_to(grid, from, group)));
        let action = walked
            .messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::Movement { action, .. } => Some(*action),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the walk is accepted: {walked:?} (from {from}, group {group})"));
        let fought = realm.handle(s, &format!("GKK{action}")).messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| {
                panic!("the cells of the team: {fought:?} (walk {walked:?}, from {from}, group {group})")
            });
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(s, &format!("Gp{mine}"));
        realm.handle(s, "GR1");
        // the two monsters of the room stand on two cells within the low-level spell's reach, each with a real low life
        // the spell takes down in one cast (the empty table's fallback does SPELL_DAMAGE at 3 AP, spec 50 §3)
        let mut spots: Vec<i32> = (0..grid.count() as i32)
            .filter(|c| *c != mine && grid.walkable(*c, false) && grid.distance(mine, *c) <= 6)
            .collect();
        spots.sort_by_key(|c| grid.distance(mine, *c));
        spots.truncate(2);
        assert_eq!(spots.len(), 2, "two cells in reach: {spots:?}");
        {
            let fight = realm.fights.get_mut(s.fight.expect("the fight goes on")).expect("the fight goes on");
            for (fighter, spot) in fight.fighters.iter_mut().filter(|f| f.team == 1).zip(spots.iter()) {
                fighter.cell = *spot;
            }
        }
        // two real casts (3 AP each) take both monsters down and the fight ends, moving to the next room
        realm.handle(s, &format!("GA3007;{}", spots[0]));
        realm.handle(s, &format!("GA3007;{}", spots[1])).messages
    }

    #[test]
    fn the_first_dungeon_is_played_from_the_keeper_through_two_rooms_to_the_treasure() {
        const KEY: u32 = 8545;
        let (mut realm, grid, _) = walking();
        let start = realm.start.0;
        let (room1, room2, treasure) = (10360, 10361, 10362);
        // the four maps share the one synthetic grid, so the character can walk on each
        realm.maps = MapIndex::with(&[
            (start, "synthetic", "ab"),
            (room1, "synthetic", ""),
            (room2, "synthetic", ""),
            (treasure, "synthetic", ""),
        ]);
        for map in [start, room1, room2, treasure] {
            realm.maps.set_grid(map, grid.clone());
        }
        // four distinct, pairwise non-adjacent walkable cells: the entry and the fixed group of each of the two rooms
        // (a group on a neighbouring cell would make the walk to it have no step, and be refused)
        let cells: Vec<i32> = (0..grid.count() as i32).filter(|c| grid.walkable(*c, false)).collect();
        let adjacent = |a: i32, b: i32| (0..8u8).any(|d| grid.neighbor(a, d, false) == b);
        // the landings are the real cells (spec 50 §2, §3: 364, 379, 320); only the two groups are chosen, the real
        // group cells of these rooms not being in the data pack
        let mut chosen: Vec<i32> = vec![364, 379, 320];
        for cell in cells {
            if chosen.iter().all(|&p| !adjacent(p, cell)) {
                chosen.push(cell);
            }
            if chosen.len() == 5 {
                break;
            }
        }
        let (entry1, group1, entry2, group2, treasure_entry) = (364, chosen[3], 379, chosen[4], 320);
        // one fixed group of the invented monsters on each room map (spec 50 §3)
        let table = crate::monsters::Table::parse(
            "9001:1:7001:100:a1120a:-1:501c1c:3\n9002:1:7002:120:ffffff:-1:-1:4\n",
            &format!("{room1}:0:0:0:0::{group1}@9001,1|9002,1\n{room2}:0:0:0:0::{group2}@9001,1|9002,1\n"),
        )
        .unwrap()
        .with_sheets("9001:1:3:5:6:3:10:0,0,0,0,0,0,0:\n9002:1:4:5:6:3:5:0,0,0,0,0,0,0:\n")
        .unwrap()
        .with_rewards("9001:1:200:50:70\n9002:1:300:10:10\n")
        .unwrap();
        realm.monsters = Monsters::place(&table, &realm.maps, &Npcs::default());
        let first = realm.monsters.group(room1, 0, 0, &realm.maps, &Npcs::default()).map(|g| g.cell).unwrap();
        let second = realm.monsters.group(room2, 0, 0, &realm.maps, &Npcs::default()).map(|g| g.cell).unwrap();
        // the keeper (standard form) on the start map opens on question 3828 and leads to the first room
        realm.npcs = Npcs::parse(&format!("{start}:250:2:886:7104:100:0:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.dungeons = crate::dungeons::Dungeons::parse(&format!(
            "E886:3828:{KEY}:3358:3358:{room1}:{entry1}:1\nS{room1}:{room2}:{entry2}\nS{room2}:{treasure}:{treasure_entry}\n"
        ))
        .unwrap();
        realm.items = ItemTable::parse(&format!("{KEY}:10:1:1:40::\n")).unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");
        let id = realm.characters.named("Bow").unwrap().id;

        // the key answer takes one key and goes to the first room
        realm.inventories.add("Bow", KEY, 1, "");
        realm.handle(&mut bow, "DC-1");
        let entered = realm.handle(&mut bow, "DR3828|3358").messages;
        assert!(
            entered.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == room1)),
            "{entered:?}"
        );
        assert_eq!(realm.place_of(id.0), Some((room1, entry1)));
        assert!(realm.inventories.of("Bow").is_empty(), "the key is spent");
        realm.handle(&mut bow, "GI");

        // winning the first room's fight takes the character to the second room
        let won1 = win_room_fight(&mut realm, &mut bow, &grid, entry1, first);
        assert!(won1.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == room2)), "{won1:?}");
        assert_eq!(realm.place_of(id.0), Some((room2, entry2)));
        realm.handle(&mut bow, "GI");

        // winning the second room's fight (the boss) takes the character to the treasure
        let won2 = win_room_fight(&mut realm, &mut bow, &grid, entry2, second);
        assert!(won2.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == treasure)), "{won2:?}");
        assert_eq!(realm.place_of(id.0), Some((treasure, treasure_entry)));
    }

    #[test]
    fn a_win_outside_a_room_or_a_loss_inside_one_does_not_move_to_the_next_room() {
        let (realm, id, ended) = fight_in_room(false, true);
        assert!(!ended.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 10360)), "{ended:?}");
        assert_eq!(realm.place_of(id.0).map(|p| p.0), Some(realm.start.0));
        let (realm, id, ended) = fight_in_room(true, false);
        assert!(!ended.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 10360)), "{ended:?}");
        assert_eq!(realm.place_of(id.0).map(|p| p.0), Some(realm.start.0), "the loser stays or goes to its save point");
    }

    #[test]
    fn the_first_dungeon_room_fight_is_played_against_the_real_973_sheet() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        let room = 10360;
        // the start map and the first dungeon room share the one synthetic grid, so the character walks to the room's
        // fixed group and the win can drop it on a walkable cell of the next room (spec 50 §3)
        realm.maps = MapIndex::with(&[(map, "synthetic", "ab"), (room, "synthetic", "")]);
        realm.maps.set_grid(map, grid.clone());
        realm.maps.set_grid(room, grid.clone());
        // grade 1 of 973, the class monster of the tutorial (spec 31 §3, §11), with a real AI (the ninth field, ia 1,
        // spec 44 §1) and its real sheet: life 15, 4 AP, 2 MP, spells 250 and 259 at level 1 (spec 31 §3, fight data). Nothing
        // here is a number chosen in the test (spec 50 §3).
        let table =
            crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
                .unwrap()
                .with_rewards("973:1:50:50:70\n")
                .unwrap()
                // the real drop lines of 973 from the data pack (spec 41 §4r), with the item lines they point to
                .with_drops(
                    "973:385:-1::0:19,20,21,22,25\n973:884:-1::0:60,65,70,75,80\n973:885:-1::0:70,71,72,73,74\n\
                     973:2428:-1::100:0.5,0.5,0.5,0.5,0.5\n973:2460:-1::200:1,1,1,1,1\n973:8545:-1::0:1,1,1,1,1\n",
                )
                .unwrap();
        realm.items =
            ItemTable::parse("385:15:9:1:1::\n884:56:2:1:1::\n885:57:2:1:1::\n2428:1:1:1:1::\n8545:1:1:1:1::\n")
                .unwrap();
        realm.monsters = Monsters::place(&table, &realm.maps, &Npcs::default());
        let group = realm.monsters.group(map, 0, 0, &realm.maps, &Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 2 (Bow's class), 3 AP, range 1 to 6, 4 of neutral damage, and the
        // monster's own two spells (250 drains PA, 259 does 1 to 5), as the tables write them (spec 31 §3, fight data)
        realm.spells.table =
            crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n")
                .unwrap()
                .with_types("7:0\n250:0\n259:0\n")
                .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        // the map is a room of the first dungeon: winning its fight takes the character to the next room (spec 50 §3)
        realm.dungeons = Dungeons::parse(&format!("S{map}:{room}:364\n")).unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        // walk to the room's group and start the fight
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = bow.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 1), "4 AP, 2 MP, and the real AI (ia 1)");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");

        // the character walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: std::collections::HashSet<i32> =
                fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Bow").expect("Bow").life.unwrap_or(i64::MAX);
        let mut walked = false;
        let mut won: Vec<ServerMessage> = Vec::new();
        for _ in 0..80 {
            if bow.fight.is_none() {
                break;
            }
            let fight_id = bow.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut bow, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the character walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = bow.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                won = realm.handle(&mut bow, &format!("GA3007;{foe}")).messages;
                if bow.fight.is_none() {
                    break;
                }
                let now = snapshot(&realm, bow.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 7 takes life off the sheet's monster: {won:?}");
            }
            if bow.fight.is_some() {
                realm.handle(&mut bow, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(bow.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Bow").expect("Bow").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level character survives the monster's turns ({life_before} -> {life_after})");
        // the win moves the character to the next room (spec 50 §3)
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == room)),
            "the win takes the character to the next room: {won:?}"
        );
        assert!(bow.fight.is_none(), "the fight is over");
        let id = realm.characters.named("Bow").unwrap().id;
        assert_eq!(realm.place_of(id.0), Some((room, 364)), "the character stands in the next room");
        let bag: Vec<(u32, u32)> = realm.inventories.of("Bow").iter().map(|i| (i.model, i.quantity)).collect();
        // the fight seed is fixed (the character and the group's cell, spec 41 §4r), so the roll is the same every run:
        // of the six real lines only 884 (grade 1, 60 %) lands; 2460 stays out because its ceil 200 passes the
        // prospecting of 100, and the 0.5 % and 1 % lines and 385 (19 %) miss on the seed's rolls
        assert_eq!(bag, vec![(884, 1)], "the one drop that the seed's roll lets through");
    }

    /// Walks to the room's fixed group of `template`, starts the fight, places, and brings the monster down by walking
    /// the fight grid to it (its cell is never rewritten) and casting the level-1 class spell 143. Asserts the monster
    /// carries its real grade-1 sheet (spec 50 §3). Returns the messages of the blow that ends the fight, which carry
    /// the move to the next room when the map is a room, and the life each earlier cast took off the monster.
    fn win_room_by_walking(
        realm: &mut Realm,
        s: &mut Session,
        grid: &retro_game::grid::Grid,
        from: i32,
        group: i32,
        template: u32,
    ) -> (Vec<ServerMessage>, Vec<i64>) {
        let walked = realm.handle(s, &format!("GA001{}", walk_to(grid, from, group)));
        let action = walked
            .messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::Movement { action, .. } => Some(*action),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the walk is accepted: {walked:?} (from {from}, group {group})"));
        let fought = realm.handle(s, &format!("GKK{action}")).messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = s.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(template))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        let (life, ap, mp, ia, spells): (i64, i64, i64, u8, Vec<(u32, u8)>) = match template {
            973 => (15, 4, 2, 1, vec![(250, 1), (259, 1)]),
            1002 => (70, 1, 1, 0, vec![(35, 1), (34, 1)]),
            _ => panic!("no grade-1 sheet for {template}"),
        };
        assert_eq!(foe.1, life, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (ap, mp, ia), "the sheet's AP, MP and AI");
        assert_eq!(foe.5, spells, "the spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(s, &format!("Gp{mine}"));
        realm.handle(s, "GR1");
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(template)).expect("the monster");
            let occupied: std::collections::HashSet<i32> =
                fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
        let mut won: Vec<ServerMessage> = Vec::new();
        let mut damage: Vec<i64> = Vec::new();
        for _ in 0..200 {
            if s.fight.is_none() {
                break;
            }
            let fight_id = s.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(s, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the character walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = s.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                won = realm.handle(s, &format!("GA300143;{foe}")).messages;
                if s.fight.is_none() {
                    break;
                }
                let now = snapshot(realm, s.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 143 takes life off the sheet's monster: {won:?}");
                damage.push(life - now);
            }
            if s.fight.is_some() {
                realm.handle(s, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(s.fight.is_none(), "the fight is over");
        (won, damage)
    }

    #[test]
    fn the_level_two_spell_143_is_cast_in_a_real_fight_against_the_973_sheet() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        let room = 10360;
        realm.maps = MapIndex::with(&[(map, "synthetic", "ab"), (room, "synthetic", "")]);
        realm.maps.set_grid(map, grid.clone());
        realm.maps.set_grid(room, grid.clone());
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        // grade 1 of 973 as in the first room (spec 31 §3, §11, §52)
        let table =
            crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
                .unwrap()
                .with_rewards("973:1:50:50:70\n")
                .unwrap();
        realm.monsters = Monsters::place(&table, &realm.maps, &Npcs::default());
        let group = realm.monsters.group(map, 0, 0, &realm.maps, &Npcs::default()).map(|g| g.cell).unwrap();
        // spec 41 §4l: both lines of spell 143 as the data pack writes them (level 2 is `143:2:4:1:1:1:100,2,3|5,2,-1`)
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n143:2:4:1:1:1:100,2,3|5,2,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        realm.dungeons = Dungeons::parse(&format!("S{map}:{room}:364\n")).unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");
        // the character earns its spell point (spec 42 §3) and raises 143 to level 2 for 1 point (spec 17 §1)
        let id = realm.characters.named("Warrior").unwrap().id;
        realm.characters.get_mut(id).expect("Warrior").grant_level_points(1);
        let done = realm.handle(&mut warrior, "SB143").messages;
        assert!(matches!(done[0], ServerMessage::SpellUpgraded { spell: 143, level: 2 }), "{done:?}");
        assert_eq!(realm.characters.get(id).expect("Warrior").spell_levels, vec![(143, 2)]);

        // spec 41 §4l: the level 2 line takes 2 to 3 of life off the 973 per cast (level 1 would take 1 to 2)
        let (_, damage) = win_room_by_walking(&mut realm, &mut warrior, &grid, from, group, 973);
        assert!(!damage.is_empty(), "at least one cast that left the monster alive");
        assert!(damage.iter().all(|d| (2..=3).contains(d)), "level 2 deals 2 to 3 per cast: {damage:?}");
    }

    #[test]
    fn the_next_dungeon_room_fight_is_played_against_the_real_1002_sheet() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        let (room2, treasure) = (10361, 10362);
        // the first room, the next room and the treasure share the one synthetic grid, so the character walks on each
        // and the win of the first room can drop it on a walkable cell of the next (spec 50 §3)
        realm.maps = MapIndex::with(&[(map, "synthetic", "ab"), (room2, "synthetic", ""), (treasure, "synthetic", "")]);
        for m in [map, room2, treasure] {
            realm.maps.set_grid(m, grid.clone());
        }
        // three distinct, pairwise non-adjacent walkable cells: the next room's landing, its fixed group and the
        // treasure landing (a group on a neighbouring cell would make the walk to it have no step, and be refused)
        let cells: Vec<i32> = (0..grid.count() as i32).filter(|c| grid.walkable(*c, false)).collect();
        let adjacent = |a: i32, b: i32| (0..8u8).any(|d| grid.neighbor(a, d, false) == b);
        // the landings are real cells (spec 50 §2, §3); only the group cell is chosen
        let mut chosen: Vec<i32> = vec![379, 320];
        for cell in cells {
            if chosen.iter().all(|&p| !adjacent(p, cell)) {
                chosen.push(cell);
            }
            if chosen.len() == 3 {
                break;
            }
        }
        let (entry2, group2, entry3) = (379, chosen[2], 320);
        // grade 1 of 973 in the first room (spec 31 §3, §11, §52) and grade 1 of 1002, the boss, in the next
        // (spec 31 §20, §52), both as the data pack writes them; nothing here is a number chosen in the test
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse(
            "973:1:1571:100:-1:-1:-1:1:1\n1002:1:20:100:-1:-1:-1:10\n",
            &format!("{map}:0:0:0:0::-1@973,1\n{room2}:0:0:0:0::{group2}@1002,1\n"),
        )
        .unwrap()
        .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n1002:1:10:70:1:1:0:5,5,5,5,5,2,2:35@1,34@1\n")
        .unwrap()
        .with_rewards("973:1:50:50:70\n1002:1:2000:0:0\n")
        .unwrap();
        realm.monsters = Monsters::place(&table, &realm.maps, &Npcs::default());
        let group1 = realm.monsters.group(map, 0, 0, &realm.maps, &Npcs::default()).map(|g| g.cell).unwrap();
        // the level-1 spell of breed 8 (the test class, spec 31 §2), the 973's own two spells (250 drains PA, 259 does
        // 1 to 5) and the boss's own two (34 and 35, both the effect 181 of invocation), as the tables write them
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n34:1:5:1:1:1:181,43,1\n35:1:6:1:1:1:181,36,1\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        // winning the first room's fight moves the character to the next room; winning the next room's moves it to the
        // treasure (spec 50 §3)
        realm.dungeons = Dungeons::parse(&format!("S{map}:{room2}:{entry2}\nS{room2}:{treasure}:{entry3}\n")).unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");
        let id = realm.characters.named("Warrior").unwrap().id;

        // win the first room against the real 973, walking to it, and the win moves the character to the next room
        let (won1, _) = win_room_by_walking(&mut realm, &mut warrior, &grid, from, group1, 973);
        assert!(
            won1.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == room2)),
            "the win takes the character to the next room: {won1:?}"
        );
        assert_eq!(realm.place_of(id.0), Some((room2, entry2)), "the character stands in the next room");
        realm.handle(&mut warrior, "GI");

        // win the next room against the real 1002 boss, walking to it, and reach the treasure
        let (won2, _) = win_room_by_walking(&mut realm, &mut warrior, &grid, entry2, group2, 1002);
        assert!(
            won2.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == treasure)),
            "the win takes the character to the treasure: {won2:?}"
        );
        assert_eq!(realm.place_of(id.0), Some((treasure, entry3)), "the character reaches the treasure");
    }

    /// Bow (already in the game, dropped on the room map by the keeper) wins the room's fight against one monster that
    /// fights back: the low-level class spell takes 4 of its real 6 life, it takes its turn (ia 1), and the second
    /// cast wins. Returns the messages of the winning blow, which carry the move to the next room (spec 50 §3).
    fn win_room_fight_back(
        realm: &mut Realm,
        s: &mut Session,
        grid: &retro_game::grid::Grid,
        from: i32,
        group: i32,
        template: u32,
    ) -> Vec<ServerMessage> {
        let walked = realm.handle(s, &format!("GA001{}", walk_to(grid, from, group)));
        let action = walked
            .messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::Movement { action, .. } => Some(*action),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the walk is accepted: {walked:?} (from {from}, group {group})"));
        let fought = realm.handle(s, &format!("GKK{action}")).messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?} (walk {walked:?})"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(s, &format!("Gp{mine}"));
        realm.handle(s, "GR1");
        // the monster is next to the character; the first class cast takes 4 of its real 6 life, so it survives
        let monster_cell = grid.neighbor(mine, 1, true);
        let life_before = realm.characters.named("Bow").expect("Bow").life.unwrap_or(i64::MAX);
        {
            let fight = realm.fights.get_mut(s.fight.expect("the fight goes on")).expect("the fight goes on");
            let target = fight.fighters.iter_mut().find(|f| f.template == Some(template)).expect("the monster");
            target.cell = monster_cell;
        }
        let first = realm.handle(s, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 4-damage class spell leaves the 6-life monster alive: {first:?}"
        );
        // the monster plays on its own (ia 1); the turn comes back to the low-level character, still unharmed
        let passed = realm.handle(s, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id != 1)),
            "the monster took its turn: {passed:?}"
        );
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
            "the turn comes back to the character after the monster plays: {passed:?}"
        );
        let life_after = realm.characters.named("Bow").expect("Bow").life.unwrap_or(i64::MAX);
        assert!(
            life_after >= life_before && life_after > 0,
            "the low-level character survives the monster's turn ({life_before} -> {life_after})"
        );
        // the second class cast takes the last 2 life: the fight ends (GE) with no override of the monster's life
        realm.handle(s, &format!("GA3007;{monster_cell}")).messages
    }

    #[test]
    fn the_first_dungeon_is_played_to_the_treasure_against_a_monster_that_fights_back() {
        const KEY: u32 = 8545;
        let (mut realm, grid, _from) = walking();
        let start = realm.start.0;
        let (room, treasure) = (10360, 10361);
        // the three maps share the one synthetic grid, so the character walks on each (spec 50 §2, §3)
        realm.maps =
            MapIndex::with(&[(start, "synthetic", "ab"), (room, "synthetic", ""), (treasure, "synthetic", "")]);
        for map in [start, room, treasure] {
            realm.maps.set_grid(map, grid.clone());
        }
        // three distinct, pairwise non-adjacent walkable cells: the keeper's landing, the room's fixed group, the
        // treasure landing (a group on a neighbouring cell would make the walk to it have no step, and be refused)
        let cells: Vec<i32> = (0..grid.count() as i32).filter(|c| grid.walkable(*c, false)).collect();
        let adjacent = |a: i32, b: i32| (0..8u8).any(|d| grid.neighbor(a, d, false) == b);
        // the landings are real cells (spec 50 §2, §3); only the group cell is chosen
        let mut chosen: Vec<i32> = vec![364, 379];
        for cell in cells {
            if chosen.iter().all(|&p| !adjacent(p, cell)) {
                chosen.push(cell);
            }
            if chosen.len() == 3 {
                break;
            }
        }
        let (entry, group_cell, treasure_entry) = (364, chosen[2], 379);
        // one monster in the room with a real AI (ia 1), a real low life of 6 and its own 1-damage spell, so it takes
        // its turn and the low-level character wins while it fights back (spec 50 §3; spec 44)
        let table = crate::monsters::Table::parse(
            "9001:1:7001:100:a1120a:-1:501c1c:1\n",
            &format!("{room}:0:0:0:0::{group_cell}@9001,1\n"),
        )
        .unwrap()
        .with_sheets("9001:1:3:6:6:3:10:0,0,0,0,0,0,0:8@1\n")
        .unwrap()
        .with_rewards("9001:1:200:50:70\n")
        .unwrap();
        realm.monsters = Monsters::place(&table, &realm.maps, &Npcs::default());
        let group = realm.monsters.group(room, 0, 0, &realm.maps, &Npcs::default()).map(|g| g.cell).unwrap();
        // the keeper (standard form) on the start map opens on question 3828 and leads to the room; winning the room's
        // fight leads to the treasure (spec 50 §2, §3)
        realm.npcs = Npcs::parse(&format!("{start}:250:2:886:7104:100:0:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.dungeons = crate::dungeons::Dungeons::parse(&format!(
            "E886:3828:{KEY}:3358:3358:{room}:{entry}:1\nS{room}:{treasure}:{treasure_entry}\n"
        ))
        .unwrap();
        realm.items = ItemTable::parse(&format!("{KEY}:10:1:1:40::\n")).unwrap();
        // the low-level class spell (breed 2, 3 AP, 4 of neutral damage) and the monster's own 1-damage spell (spec 43)
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n8:1:3:1:6:0:100,1,1\n")
            .unwrap()
            .with_types("7:0\n8:0\n")
            .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");
        let id = realm.characters.named("Bow").unwrap().id;

        // the key answer takes one key and goes to the room
        realm.inventories.add("Bow", KEY, 1, "");
        realm.handle(&mut bow, "DC-1");
        let entered = realm.handle(&mut bow, "DR3828|3358").messages;
        assert!(
            entered.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == room)),
            "{entered:?}"
        );
        assert_eq!(realm.place_of(id.0), Some((room, entry)));
        assert!(realm.inventories.of("Bow").is_empty(), "the key is spent");
        realm.handle(&mut bow, "GI");

        // winning the room's fight against the monster that fights back takes the character to the treasure
        let won = win_room_fight_back(&mut realm, &mut bow, &grid, entry, group, 9001);
        assert!(won.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == treasure)), "{won:?}");
        assert_eq!(realm.place_of(id.0), Some((treasure, treasure_entry)), "the character reaches the treasure");
        assert!(bow.fight.is_none(), "the fight is over");
    }

    /// One fight step toward `foe` that the character can pay with `mp`, closer than `from` (spec 41 §4k).
    fn fight_step(
        grid: &retro_game::grid::Grid,
        occupied: &std::collections::HashSet<i32>,
        from: i32,
        foe: i32,
        mp: i64,
    ) -> Option<MovePath> {
        if mp <= 0 {
            return None;
        }
        let now = grid.distance(from, foe);
        let mut best: Option<(i32, usize, Vec<i32>)> = None;
        for cell in 0..grid.count() as i32 {
            if cell == from || occupied.contains(&cell) || !grid.walkable(cell, true) {
                continue;
            }
            let dist = grid.distance(cell, foe);
            if dist >= now {
                continue;
            }
            let options = retro_game::pathfinding::PathOptions {
                in_fight: true,
                occupied: occupied.clone(),
                max_steps: Some(mp as usize),
            };
            let Some(cells) = retro_game::pathfinding::find_path(grid, from, cell, &options) else { continue };
            let steps = cells.len();
            let take = match &best {
                None => true,
                Some((d, s, _)) => dist < *d || (dist == *d && steps < *s),
            };
            if take {
                best = Some((dist, steps, cells));
            }
        }
        let (_, _, cells) = best?;
        retro_game::pathfinding::compress(grid, from, &cells, true)
    }

    #[test]
    fn the_first_dungeon_room_is_won_by_walking_to_a_real_monster_that_fights_back() {
        const KEY: u32 = 8545;
        let (mut realm, grid, _from) = walking();
        let start = realm.start.0;
        let (room, treasure) = (10360, 10361);
        // the three maps share the one synthetic grid, so the character walks on each (spec 50 §2, §3)
        realm.maps =
            MapIndex::with(&[(start, "synthetic", "ab"), (room, "synthetic", ""), (treasure, "synthetic", "")]);
        for map in [start, room, treasure] {
            realm.maps.set_grid(map, grid.clone());
        }
        // three distinct, pairwise non-adjacent walkable cells: the keeper's landing, the room's fixed group, the
        // treasure landing (a group on a neighbouring cell would make the walk to it have no step, and be refused)
        let cells: Vec<i32> = (0..grid.count() as i32).filter(|c| grid.walkable(*c, false)).collect();
        let adjacent = |a: i32, b: i32| (0..8u8).any(|d| grid.neighbor(a, d, false) == b);
        // the landings are real cells (spec 50 §2, §3); only the group cell is chosen
        let mut chosen: Vec<i32> = vec![364, 379];
        for cell in cells {
            if chosen.iter().all(|&p| !adjacent(p, cell)) {
                chosen.push(cell);
            }
            if chosen.len() == 3 {
                break;
            }
        }
        let (entry, group_cell, treasure_entry) = (364, chosen[2], 379);
        // grade 1 of 973, the class monster of the tutorial (spec 31 §3, §11), with a real AI (the ninth field, ia 1,
        // spec 44 §1) so it moves and casts on its turn, and its real sheet: life 15, 4 AP, 2 MP, spells 250 and 259 at
        // level 1 (spec 31 §3, fight data). Nothing here is a number chosen in the test.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse(
            "973:1:1571:100:-1:-1:-1:1:1\n",
            &format!("{room}:0:0:0:0::{group_cell}@973,1\n"),
        )
        .unwrap()
        .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
        .unwrap()
        .with_rewards("973:1:50:50:70\n")
        .unwrap();
        realm.monsters = Monsters::place(&table, &realm.maps, &Npcs::default());
        let group = realm.monsters.group(room, 0, 0, &realm.maps, &Npcs::default()).map(|g| g.cell).unwrap();
        // the keeper (standard form) on the start map leads to the room; winning the room's fight leads to the treasure
        realm.npcs = Npcs::parse(&format!("{start}:250:2:886:7104:100:0:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.dungeons = crate::dungeons::Dungeons::parse(&format!(
            "E886:3828:{KEY}:3358:3358:{room}:{entry}:1\nS{room}:{treasure}:{treasure_entry}\n"
        ))
        .unwrap();
        realm.items = ItemTable::parse(&format!("{KEY}:10:1:1:40::\n")).unwrap();
        // the level-1 spell of breed 8 (the test class, spec 31 §2): 4 AP, range 1, 1 to 2 of neutral damage, and the
        // monster's own two spells (250 drains AP, 259 does 1 to 5), all as the tables write them (spec 31 §3, fight data)
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");
        let id = realm.characters.named("Warrior").unwrap().id;

        // the key answer takes one key and goes to the room
        realm.inventories.add("Warrior", KEY, 1, "");
        realm.handle(&mut warrior, "DC-1");
        let entered = realm.handle(&mut warrior, "DR3828|3358").messages;
        assert!(
            entered.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == room)),
            "{entered:?}"
        );
        assert_eq!(realm.place_of(id.0), Some((room, entry)));
        realm.handle(&mut warrior, "GI");

        // walk to the room's group and start the fight
        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, entry, group)));
        let fought = realm.handle(&mut warrior, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = warrior.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 1), "4 AP, 2 MP, and the real AI (ia 1)");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        // the character walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: std::collections::HashSet<i32> =
                fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(i64::MAX);
        let mut walked = false;
        let reached_by_foe = {
            let (mine, _, foe, _, _) = snapshot(&realm, warrior.fight.expect("the fight goes on"));
            grid.distance(mine, foe) == 1
        };
        let mut won: Vec<ServerMessage> = Vec::new();
        for _ in 0..80 {
            if warrior.fight.is_none() {
                break;
            }
            let fight_id = warrior.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut warrior, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the character walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = warrior.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                won = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 143 takes life off the sheet's monster: {won:?}");
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        // the monster plays first by initiative: its opening turn may already close the distance, so the walk is
        // only needed when it did not
        assert!(walked || reached_by_foe, "the two met, by the character's walk or by the monster's opening");
        assert!(warrior.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level character survives the monster's turns ({life_before} -> {life_after})");
        // the win moves the character to the treasure (spec 50 §3)
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == treasure)),
            "the win takes the character to the treasure: {won:?}"
        );
        assert_eq!(realm.place_of(id.0), Some((treasure, treasure_entry)), "the character reaches the treasure");
    }

    #[test]
    fn the_first_dungeon_boss_room_is_won_by_walking_to_a_real_boss() {
        const KEY: u32 = 8545;
        let (mut realm, grid, _from) = walking();
        let start = realm.start.0;
        let (room, treasure) = (10360, 10361);
        // the three maps share the one synthetic grid, so the character walks on each (spec 50 §2, §3)
        realm.maps =
            MapIndex::with(&[(start, "synthetic", "ab"), (room, "synthetic", ""), (treasure, "synthetic", "")]);
        for map in [start, room, treasure] {
            realm.maps.set_grid(map, grid.clone());
        }
        // three distinct, pairwise non-adjacent walkable cells: the keeper's landing, the room's fixed group, the
        // treasure landing (a group on a neighbouring cell would make the walk to it have no step, and be refused)
        let cells: Vec<i32> = (0..grid.count() as i32).filter(|c| grid.walkable(*c, false)).collect();
        let adjacent = |a: i32, b: i32| (0..8u8).any(|d| grid.neighbor(a, d, false) == b);
        // the landings are real cells (spec 50 §2, §3); only the group cell is chosen
        let mut chosen: Vec<i32> = vec![364, 379];
        for cell in cells {
            if chosen.iter().all(|&p| !adjacent(p, cell)) {
                chosen.push(cell);
            }
            if chosen.len() == 3 {
                break;
            }
        }
        let (entry, group_cell, treasure_entry) = (364, chosen[2], 379);
        // grade 1 of 1002, the boss of the first dungeon (figure 20, level 10; the monster NPC 880 fights in
        // quest 191, spec 31 §20), with its real sheet: life 70, 1 PA, 1 PM, spells 35 and 34 at level 1
        // (spec 31 §3, fight data). Nothing here is chosen in the test.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse(
            "1002:1:20:100:-1:-1:-1:10\n",
            &format!("{room}:0:0:0:0::{group_cell}@1002,1\n"),
        )
        .unwrap()
        .with_sheets("1002:1:10:70:1:1:0:5,5,5,5,5,2,2:35@1,34@1\n")
        .unwrap()
        .with_rewards("1002:1:2000:0:0\n")
        .unwrap();
        realm.monsters = Monsters::place(&table, &realm.maps, &Npcs::default());
        let group = realm.monsters.group(room, 0, 0, &realm.maps, &Npcs::default()).map(|g| g.cell).unwrap();
        // the keeper (standard form) on the start map leads to the boss room; winning the fight leads to the treasure
        realm.npcs = Npcs::parse(&format!("{start}:250:2:886:7104:100:0:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.dungeons = crate::dungeons::Dungeons::parse(&format!(
            "E886:3828:{KEY}:3358:3358:{room}:{entry}:1\nS{room}:{treasure}:{treasure_entry}\n"
        ))
        .unwrap();
        realm.items = ItemTable::parse(&format!("{KEY}:10:1:1:40::\n")).unwrap();
        // the level-1 spell of breed 8 (the test class, spec 31 §2): 4 PA, range 1, 1 to 2 of neutral damage, and the
        // boss's own two spells (34 and 35, both the effect 181 of invocation), as the tables write them (spec 31 §3, fight data)
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n34:1:5:1:1:1:181,43,1\n35:1:6:1:1:1:181,36,1\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");
        let id = realm.characters.named("Warrior").unwrap().id;

        // the key answer takes one key and goes to the boss room
        realm.inventories.add("Warrior", KEY, 1, "");
        realm.handle(&mut warrior, "DC-1");
        let entered = realm.handle(&mut warrior, "DR3828|3358").messages;
        assert!(
            entered.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == room)),
            "{entered:?}"
        );
        assert_eq!(realm.place_of(id.0), Some((room, entry)));
        realm.handle(&mut warrior, "GI");

        // walk to the room's group and start the fight
        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, entry, group)));
        let fought = realm.handle(&mut warrior, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = warrior.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(1002))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the boss");
        assert_eq!(foe.1, 70, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (1, 1, 0), "1 PA, 1 PM, and the sheet's IA (no ninth field, ia 0)");
        assert_eq!(foe.5, vec![(35, 1), (34, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        // the character walks the fight grid to the boss (its cell is never rewritten) and casts the level-1 spell
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let boss = fight.fighters.iter().find(|f| f.template == Some(1002)).expect("the boss");
            let occupied: std::collections::HashSet<i32> =
                fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, boss.cell, boss.life, occupied)
        };
        let life_before = realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(i64::MAX);
        let mut walked = false;
        let mut won: Vec<ServerMessage> = Vec::new();
        for _ in 0..200 {
            if warrior.fight.is_none() {
                break;
            }
            let fight_id = warrior.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut warrior, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the character walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = warrior.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                won = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 143 takes life off the sheet's boss: {won:?}");
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        assert!(walked, "the character reached the boss by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level character survives to the end ({life_before} -> {life_after})");
        // the win moves the character to the treasure (spec 50 §3)
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == treasure)),
            "the win takes the character to the treasure: {won:?}"
        );
        assert_eq!(realm.place_of(id.0), Some((treasure, treasure_entry)), "the character reaches the treasure");
    }

    #[test]
    fn losing_a_dungeon_room_takes_the_levels_energy_and_returns_to_the_save_point() {
        let (mut realm, grid, from, group) = group_realm();
        let map = realm.start.0;
        let (save, treasure) = (10360, 10361);
        // the start map, the save point map and the treasure share the one synthetic grid, so the character walks on
        // each and the win of the room could drop it on a walkable cell of the next (spec 50 §3, §4)
        realm.maps = MapIndex::with(&[(map, "synthetic", "ab"), (save, "synthetic", ""), (treasure, "synthetic", "")]);
        for m in [map, save, treasure] {
            realm.maps.set_grid(m, grid.clone());
        }
        // the start map is a room of the dungeon whose victory leads to the treasure; losing it does not (spec 50 §4)
        realm.dungeons = Dungeons::parse(&format!("S{map}:{treasure}:379\n")).unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut s = log_in(&mut realm, 1);
        realm.handle(&mut s, "GI");
        let id = realm.characters.named("Bow").unwrap().id;
        // the save point is another map of the realm; a loser with energy returns to it (spec 41 §22, spec 50 §4)
        realm.characters.set_save_point(id, (save, 364));
        realm.characters.set_energy(id, energy::MAX_ENERGY);
        // walk to the room's group and start the fight
        realm.handle(&mut s, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s, "GKK1");
        let fight = realm.fights.get_mut(s.fight.expect("the fight goes on")).expect("the fight goes on");
        let me = fight.heroes[0];
        for f in fight.fighters.iter_mut().filter(|f| f.id == me) {
            f.life = 0;
        }
        let ended = realm.handle(&mut s, "Gt").messages;
        // the loss takes ten energy for each level (Bow is level 5) and says so before the end (spec 41 §15)
        let loss = ended.iter().position(|m| *m == info("034", "50")).expect("the loss is said");
        let end = ended.iter().position(|m| matches!(m, ServerMessage::FightEnded { .. })).expect("the end");
        assert!(loss < end, "the loss comes before the end: {ended:?}");
        assert_eq!(realm.characters.get(id).unwrap().energy, 9_950);
        assert_eq!(sheet_of(&ended).life().map(|(now, _)| now), Some(1), "a loser with energy keeps one point of life");
        // the loser goes back to its save point, not to the room's victory destination (spec 50 §4, spec 41 §22)
        assert!(
            ended.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == save)),
            "the map of the save point is sent: {ended:?}"
        );
        assert!(
            !ended.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == treasure)),
            "the loser is not taken to the next room: {ended:?}"
        );
        assert_eq!(realm.place_of(id.0), Some((save, 364)), "the loser stands on its save point");
    }
}
