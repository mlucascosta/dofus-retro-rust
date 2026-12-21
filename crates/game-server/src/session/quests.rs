//! Quest book of one character (spec 41 §26): `QL` lists the quests the character has, `QS` says the step.
//! Completing a step pays its reward and, on the last step, finishes the quest.

use super::*;

use crate::experience::MAX_LEVEL;
use crate::quests::{QuestGain, Reward};

/// The quests of `quests` that the port start table actually starts, in that order (spec 46 §28). A quest below its
/// minimum level, one whose `Q` condition does not hold, or one [`crate::quests::QuestBooks::begin`] refuses, is left
/// out.
pub(super) fn begin_listed(world: &World, id: CharacterId, quests: &[u32]) -> Vec<u32> {
    if quests.is_empty() {
        return Vec::new();
    }
    let (level, facts) = opening_facts(world, id);
    world.quest_books.open_from_table(id, level, &facts, quests.iter().copied())
}

/// `Im054` for each quest [`begin_listed`] started, in that order.
pub(super) fn start_notices(quests: &[u32]) -> Vec<ServerMessage> {
    quests.iter().map(|quest| ServerMessage::Info { code: "054".to_owned(), params: Some(quest.to_string()) }).collect()
}

/// Level and condition facts for a port start. A missing character is level 1 with empty facts.
pub(super) fn opening_facts(world: &World, id: CharacterId) -> (u32, crate::conditions::Facts) {
    let Some(c) = world.characters.get(id) else {
        return (1, crate::conditions::Facts::default());
    };
    let worn = worn_bonus(c, world.inventories, world.items);
    let level = c.level;
    let facts = facts_of(c, &worn, world.inventories, world.quest_books, &world.gathering.jobs);
    (level, facts)
}

/// `Im055` for each quest that just gained an objective, then the step reward when that completed the step.
/// A last step sends `Im056` before the reward (spec 41 §26).
pub(super) fn quest_notices(world: &mut World, id: CharacterId, gains: Vec<QuestGain>) -> Vec<ServerMessage> {
    let mut by_quest = std::collections::BTreeMap::new();
    for gain in gains {
        let quest = gain.quest;
        let have = by_quest.entry(quest).or_insert(QuestGain { quest, reward: None, finished: false });
        if gain.reward.is_some() {
            have.reward = gain.reward;
        }
        have.finished |= gain.finished;
    }
    let mut messages = Vec::new();
    for (quest, gain) in by_quest {
        messages.push(ServerMessage::Info { code: "055".to_owned(), params: Some(quest.to_string()) });
        if gain.finished {
            messages.push(ServerMessage::Info { code: "056".to_owned(), params: Some(quest.to_string()) });
        }
        if let Some(reward) = gain.reward {
            messages.extend(pay_reward(world, id, &reward));
        }
    }
    messages
}

/// Experience (`Im08`), levels (`AN`), kamas (`Im045`) and items (`OAKO`, `Ow`, `Im021`) of one step reward.
/// A zero amount, an empty reward, or an item model the table lacks, sends nothing for that part.
pub(super) fn pay_reward(world: &mut World, id: CharacterId, reward: &Reward) -> Vec<ServerMessage> {
    let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
        return Vec::new();
    };
    let mut messages = Vec::new();
    if reward.xp > 0 || reward.kamas > 0 {
        let (before, xp_now) = world.characters.get(id).map(|c| (c.level, c.xp)).unwrap_or((1, None));
        let xp = xp_now.unwrap_or_else(|| world.levels.floor_xp(before)).saturating_add(reward.xp);
        let level = world.levels.level_for(xp).max(before).min(MAX_LEVEL);
        if let Some(c) = world.characters.get_mut(id) {
            if reward.xp > 0 {
                c.xp = Some(xp);
                c.level = level;
                c.grant_level_points(before);
            }
            if reward.kamas > 0 {
                c.kamas = c.kamas.saturating_add(reward.kamas);
            }
        }
        if reward.xp > 0 {
            messages.push(ServerMessage::Info { code: "08".to_owned(), params: Some(reward.xp.to_string()) });
            messages.extend((before + 1..=level).map(ServerMessage::LevelUp));
        }
        if reward.kamas > 0 {
            messages.push(ServerMessage::Info { code: "045".to_owned(), params: Some(reward.kamas.to_string()) });
        }
        if let Some(c) = world.characters.get(id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
        }
        if reward.xp > 0 {
            messages.extend(super::login::learned_on_level_up(world, id, before));
        }
    }
    for item in &reward.items {
        messages.extend(give_reward_item(world, &owner, item.model, item.quantity));
    }
    messages
}

/// One reward item, the same packets as a dialog that gives an item. Quantity zero, or a model with no line, gives
/// nothing.
fn give_reward_item(world: &mut World, owner: &str, model: u32, quantity: u32) -> Vec<ServerMessage> {
    if world.items.get(model).is_none() || quantity == 0 {
        return Vec::new();
    }
    let mut messages = Vec::new();
    let object = world.inventories.create(world.items, owner, model, quantity, false, world.clock_ms);
    if let Some(item) = world.inventories.of(owner).into_iter().find(|i| i.id == object) {
        messages.push(ServerMessage::ItemsAdded(vec![item]));
    }
    if let Some(c) = world.characters.named(owner) {
        messages.push(pods_of(c, world.items, world.inventories));
    }
    messages.push(ServerMessage::Info { code: "021".to_owned(), params: Some(format!("{quantity}~{model}")) });
    messages
}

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

    use crate::items::ItemTable;
    use crate::quests::{Objective, ObjectiveKind, Quest, QuestOpenings, QuestProgress, Reward, RewardItem, Step};
    use crate::scripts::Scripts;
    use crate::session::test_support::*;
    use retro_game::pathfinding::{compress, find_path, PathOptions};
    use std::collections::{BTreeSet, HashSet};

    /// The synthetic quest of spec 41 §26, with the invented reward on step 11.
    fn sample() -> Quest {
        Quest {
            id: 1,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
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

    /// The experience the character holds when the fight ends, from the end-of-fight entry of the character.
    fn xp_after_fight(messages: &[ServerMessage]) -> u64 {
        messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightEnded { raw, .. } => raw.split('|').skip(3).find_map(|e| {
                    let fields: Vec<&str> = e.split(';').collect();
                    (fields.first() == Some(&"2")).then(|| fields[7].parse().expect("experience"))
                }),
                _ => None,
            })
            .expect("the end of the fight")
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
    fn an_answer_with_several_actions_runs_them_in_order_and_ends_on_the_last() {
        let (mut realm, mut bow) = talking();
        realm.dialogs = Dialogs::parse("N7001:9001\nQ9001::9101\nQ9002::\nR9101:M1+P9002\n").unwrap();
        realm.quest_books.table_mut().insert(sample()).expect("quest");

        realm.handle(&mut bow, "DC-1");
        let reply = realm.handle(&mut bow, "DR9001|9101").messages;
        assert_eq!(reply.first(), Some(&ServerMessage::Info { code: "054".into(), params: Some("1".into()) }));
        assert_eq!(reply.len(), 2, "the notice, then the next question");
        assert!(!reply.contains(&ServerMessage::DialogEnded), "the question keeps the dialog open: {reply:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;0;;0;0");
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

        assert_eq!(realm.handle(&mut bow, "DV").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(realm.handle(&mut bow, "DC-1").messages, vec![ServerMessage::DialogStarted(-1), speech]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");
    }

    #[test]
    fn delivering_the_items_to_the_npc_marks_the_objective() {
        let (mut realm, mut bow) = talking();
        let mut quest = sample();
        quest.steps[0].objectives[0].kind = ObjectiveKind::Bring { npc: 7001, model: 9101, count: 3 };
        realm.quest_books.table_mut().insert(quest).expect("quest");
        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 1), Some(10));
        realm.items = ItemTable::parse("9101:10:1:1:40::\n").unwrap();
        realm.inventories.give("Bow", 9101, 2, "");

        assert_eq!(realm.handle(&mut bow, "DC-2").messages, vec![ServerMessage::DialogRefused]);
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 2);

        let speech =
            ServerMessage::DialogQuestion { question: 9001, params: vec!["5".into()], answers: vec![9101, 9102, 9103] };
        assert_eq!(
            realm.handle(&mut bow, "DC-1").messages,
            vec![ServerMessage::DialogStarted(-1), speech.clone()],
            "two is short of three: the bag stays and the objective stays open"
        );
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 2);
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,0;101,0||11");

        assert_eq!(realm.handle(&mut bow, "DV").messages, vec![ServerMessage::DialogEnded]);
        realm.inventories.give("Bow", 9101, 1, "");
        let delivered = realm.handle(&mut bow, "DC-1").messages;
        assert!(
            delivered.contains(&ServerMessage::Info { code: "022".into(), params: Some("3~9101".into()) }),
            "{delivered:?}"
        );
        assert_eq!(delivered.last(), Some(&ServerMessage::Info { code: "055".into(), params: Some("1".into()) }));
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 0);
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");

        assert_eq!(realm.handle(&mut bow, "DV").messages, vec![ServerMessage::DialogEnded]);
        realm.inventories.give("Bow", 9101, 3, "");
        assert_eq!(realm.handle(&mut bow, "DC-1").messages, vec![ServerMessage::DialogStarted(-1), speech]);
        assert_eq!(
            realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(),
            3,
            "already done: the bag stays"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");
    }

    #[test]
    fn winning_the_fight_alone_marks_the_monster_objective() {
        let (mut realm, grid, from, group) = group_realm();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut quest = sample();
        quest.steps[0].objectives[0].kind = ObjectiveKind::Defeat { model: 9001, count: 1 };
        quest.steps[1].objectives[0].kind = ObjectiveKind::Defeat { model: 9001, count: 1 };
        realm.quest_books.table_mut().insert(quest).expect("quest");
        let mut bow = log_in(&mut realm, 1);
        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 1), Some(10));
        realm.handle(&mut bow, "GI");
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .expect("the cells of the team");
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");

        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
        for fighter in fight.fighters.iter_mut().filter(|f| f.team == 1) {
            fighter.life = 0;
        }
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(9001)).expect("the monster");
        target.cell = monster_cell;
        target.life = 10;

        let won = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        let ge = won.iter().position(|m| matches!(m, ServerMessage::FightEnded { .. })).expect("GE");
        let notice = at(&ServerMessage::Info { code: "055".into(), params: Some("1".into()) }).expect("Im055");
        let map = won.iter().position(|m| matches!(m, ServerMessage::MapData { .. })).expect("the map");
        assert!(ge < notice && notice < map, "{won:?}");
        assert!(bow.fight.is_none(), "the fight is over");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");
    }

    /// Walks from `from` to `to` and finishes the walk (`GKK`). The answer is the map change, when `to` is an exit.
    fn finish_walk(realm: &mut Realm, bow: &mut Session, grid: &Grid, from: i32, to: i32) -> Reply {
        let walk = realm.handle(bow, &ClientMessage::RequestMove(walk_to(grid, from, to)).write());
        let [ServerMessage::Movement { action, .. }] = &walk.messages[..] else { panic!("{walk:?}") };
        let action = *action;
        realm.handle(bow, &ClientMessage::ActionFinished(action).write())
    }

    /// A walkable cell and a walkable neighbour, neither of them `avoid`, so a character can land and leave.
    fn landing(grid: &Grid, avoid: i32) -> (i32, i32) {
        for cell in 0..grid.count() as i32 {
            if cell == avoid || !grid.walkable(cell, false) {
                continue;
            }
            if let Some(next) = neighbours(grid, cell).into_iter().find(|n| n.2 && n.1 != avoid).map(|n| n.1) {
                return (cell, next);
            }
        }
        panic!("synthetic map has no walkable pair");
    }

    #[test]
    fn arriving_on_the_map_marks_the_discover_objective() {
        let (mut realm, grid, from) = walking();
        let here = realm.start.0;
        let other = 1002;
        let (_, away, _) = neighbours(&grid, from).into_iter().find(|n| n.2).expect("a cell to leave by");
        let (land, hop) = landing(&grid, away);
        let mut index = MapIndex::with(&[(here, "synthetic", "ab"), (other, "other", "cd")]);
        index.set_grid(here, grid.clone());
        index.set_grid(other, grid.clone());
        let exits = crate::maps::parse_exits(&format!(
            "{here}:{away}>{other}:{land}\n{other}:{hop}>{here}:{land}\n{here}:{hop}>{other}:{land}\n"
        ))
        .unwrap();
        realm.maps = index.with_exits(exits).unwrap();

        let mut quest = sample();
        quest.steps[0].objectives[0].kind = ObjectiveKind::Discover(here);
        quest.steps[1].objectives[0].kind = ObjectiveKind::Discover(here);
        realm.quest_books.table_mut().insert(quest).expect("quest");

        let mut bow = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut bow, &format!("AT{ticket}"));
        realm.handle(&mut bow, "AS1");
        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 1), Some(10));
        let created = realm.handle(&mut bow, "GC1").messages;
        assert!(
            !created.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "creating the game on the map does not discover it: {created:?}"
        );
        realm.handle(&mut bow, "GI");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,0;101,0||11");

        let left = finish_walk(&mut realm, &mut bow, &grid, from, away);
        assert_eq!(
            left.messages,
            vec![ServerMessage::MapData { map: MapId(other), data: MapDate("other".into()), key: MapKey("cd".into()) }]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,0;101,0||11");

        let found = finish_walk(&mut realm, &mut bow, &grid, land, hop);
        assert_eq!(
            found.messages,
            vec![
                ServerMessage::MapData {
                    map: MapId(here),
                    data: MapDate("synthetic".into()),
                    key: MapKey("ab".into())
                },
                ServerMessage::Info { code: "055".into(), params: Some("1".into()) },
            ]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");

        let left_again = finish_walk(&mut realm, &mut bow, &grid, land, hop);
        assert!(
            !left_again.messages.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "{left_again:?}"
        );
        let again = finish_walk(&mut realm, &mut bow, &grid, land, hop);
        assert_eq!(
            again.messages,
            vec![ServerMessage::MapData {
                map: MapId(here),
                data: MapDate("synthetic".into()),
                key: MapKey("ab".into())
            }]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1;101,0||11");
    }

    #[test]
    fn an_escort_quest_shows_the_walking_npc_follows_the_walk_changes_map_and_ends_on_arrival() {
        let (mut realm, grid, from) = walking();
        let (here, other, third) = (realm.start.0, 1002, 1003);
        let (_, away, _) = neighbours(&grid, from).into_iter().find(|n| n.2).expect("a cell to leave by");
        let (land, hop) = landing(&grid, away);
        let mut index = MapIndex::with(&[(here, "synthetic", "ab"), (other, "other", "cd"), (third, "third", "ef")]);
        for map in [here, other, third] {
            index.set_grid(map, grid.clone());
        }
        let exits =
            crate::maps::parse_exits(&format!("{here}:{away}>{other}:{land}\n{other}:{hop}>{third}:{land}\n")).unwrap();
        realm.maps = index.with_exits(exits).unwrap();
        realm.quest_books.set_positions(std::collections::BTreeMap::from([(third, (5, 6, 0))]));
        let objective = Objective { id: 200, kind: ObjectiveKind::Escort { x: 5, y: 6 } };
        let quest = lone(2, 20, objective, Reward { xp: 0, kamas: 0, items: vec![] }, None);
        realm.quest_books.table_mut().insert(quest).expect("quest");

        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = Session::linked(SERVER, 1);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut bow, &format!("AT{ticket}"));
        realm.handle(&mut bow, "AS1");
        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        let escort_id = -3_000_000 - bow_id.0;
        let shows = |messages: &[ServerMessage]| {
            messages.iter().any(|m| {
                matches!(m, ServerMessage::MapActors(c)
                    if c.iter().any(|c| matches!(c, ActorChange::Enter(a) if a.id() == Some(escort_id))))
            })
        };
        realm.handle(&mut bow, "GC1");
        assert!(!shows(&realm.handle(&mut bow, "GI").messages), "no quest, no escort");
        assert!(realm.quest_books.begin(bow_id, 2).is_some());
        // the entry of the map shows the escort next to the character
        realm.handle(&mut bow, "GC1");
        let entered = realm.handle(&mut bow, "GI").messages;
        assert!(shows(&entered), "{entered:?}");
        let at = realm.presence.escorts.of(bow_id).expect("escort").cell;
        assert_ne!(at, from, "never on the cell of the character");
        // a walk makes it follow with its own movement notice
        let walked = finish_walk(&mut realm, &mut bow, &grid, from, land);
        let notice = walked.messages.iter().find_map(|m| match m {
            ServerMessage::Movement { actor, .. } if *actor == escort_id => Some(()),
            _ => None,
        });
        assert!(notice.is_some(), "{walked:?}");
        // the exit takes the escort along to the next map
        let left = finish_walk(&mut realm, &mut bow, &grid, land, away);
        assert!(matches!(left.messages[0], ServerMessage::MapData { .. }));
        let there = realm.handle(&mut bow, "GI").messages;
        assert!(shows(&there), "the escort came to the new map: {there:?}");
        assert_eq!(realm.presence.escorts.of(bow_id).expect("escort").map, other);
        // arriving at the coordinates meets the objective and the escort is gone
        finish_walk(&mut realm, &mut bow, &grid, land, hop);
        assert!(!realm.quest_books.escorting(bow_id));
        let end = realm.handle(&mut bow, "GI").messages;
        assert!(!shows(&end), "{end:?}");
        assert!(realm.presence.escorts.of(bow_id).is_none());
    }

    /// One step and no neighbour, so completing it finishes the quest.
    fn lone(id: u32, step: u32, objective: Objective, reward: Reward, requires: Option<u32>) -> Quest {
        Quest {
            id,
            account: false,
            repeatable: false,
            order: None,
            requires,
            steps: vec![Step {
                id: step,
                objectives: vec![objective],
                previous: None,
                next: None,
                question: None,
                reward,
            }],
        }
    }

    #[test]
    fn the_step_reward_is_paid_when_its_last_objective_is_done_and_a_later_quest_waits() {
        let (mut realm, mut bow) = talking();
        realm.dialogs = Dialogs::parse("N7001:9001\nQ9001::9101;9102\nR9101:M1\nR9102:M2\n").unwrap();
        realm.items = ItemTable::parse("9101:10:1:1:40::\n").unwrap();
        realm.levels = crate::experience::Levels::parse("1:0\n2:10\n3:20\n4:30\n5:40\n6:80\n").unwrap();
        let reward = Reward {
            xp: 40,
            kamas: 10,
            items: vec![
                RewardItem { model: 9101, quantity: 1 },
                RewardItem { model: 9102, quantity: 0 },
                RewardItem { model: 700, quantity: 1 },
            ],
        };
        realm
            .quest_books
            .table_mut()
            .insert(lone(1, 10, Objective { id: 100, kind: ObjectiveKind::Talk(7001) }, reward, None))
            .expect("quest 1");
        realm
            .quest_books
            .table_mut()
            .insert(lone(2, 20, Objective { id: 200, kind: ObjectiveKind::Later }, Reward::default(), Some(1)))
            .expect("quest 2");

        realm.handle(&mut bow, "DC-1");
        assert_eq!(realm.handle(&mut bow, "DR9001|9102").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+", "quest 2 waits until quest 1 is finished");

        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR9001|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("1".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,0||");

        let paid = realm.handle(&mut bow, "DC-1").messages;
        let notices: Vec<String> = paid
            .iter()
            .filter_map(|m| match m {
                ServerMessage::Info { code, params } => Some(format!("{code};{}", params.as_deref().unwrap_or(""))),
                ServerMessage::LevelUp(level) => Some(format!("AN{level}")),
                _ => None,
            })
            .collect();
        assert_eq!(
            notices,
            vec![
                "055;1".to_owned(),
                "056;1".into(),
                "08;40".into(),
                "AN6".into(),
                "045;10".into(),
                "021;1~9101".into()
            ]
        );
        assert!(
            paid.iter().any(|m| matches!(m, ServerMessage::Stats(_))),
            "the sheet follows the experience and the kamas"
        );
        assert!(paid.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))), "the item enters the bag");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!((hero.xp, hero.level, hero.kamas, hero.life), (Some(80), 6, 10, None));
        let bag: Vec<(u32, u32)> = realm.inventories.of("Bow").iter().map(|i| (i.model, i.quantity)).collect();
        assert_eq!(bag, vec![(9101, 1)], "a quantity of zero and a model with no line give nothing");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,1||");

        assert_eq!(realm.handle(&mut bow, "DV").messages, vec![ServerMessage::DialogEnded]);
        let again = realm.handle(&mut bow, "DC-1").messages;
        assert!(!again.iter().any(|m| matches!(m, ServerMessage::Info { .. })), "already paid: {again:?}");
        assert_eq!(
            realm.handle(&mut bow, "DR9001|9102").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("2".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;1;;0;0|2;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS2")), "QS2;0;0|20|200,0||");
    }

    #[test]
    fn an_answer_advances_the_quest_to_the_next_step() {
        let (mut realm, mut bow) = talking();
        realm.dialogs =
            Dialogs::parse("N7001:9001\nN7002:9002\nQ9001::9101\nQ9002::9102\nR9101:M1\nR9102:A1\n").unwrap();
        let mut quest = sample();
        quest.steps[0].objectives = vec![Objective { id: 100, kind: ObjectiveKind::Talk(7001) }];
        quest.steps[0].reward = Reward::default();
        quest.steps[1].objectives = vec![Objective { id: 102, kind: ObjectiveKind::Talk(7001) }];
        quest.steps[1].reward = Reward::default();
        realm.quest_books.table_mut().insert(quest).expect("quest");

        let ask = |question, answers| ServerMessage::DialogQuestion { question, params: vec![], answers };

        realm.handle(&mut bow, "DC-2");
        assert_eq!(realm.handle(&mut bow, "DR9002|9102").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+", "no quest yet: the answer changes nothing");

        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR9001|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("1".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,0||11");

        realm.handle(&mut bow, "DC-2");
        assert_eq!(
            realm.handle(&mut bow, "DR9002|9102").messages,
            vec![ServerMessage::DialogEnded],
            "the objective is still open"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|10|100,0||11");

        assert_eq!(
            realm.handle(&mut bow, "DC-1").messages,
            vec![
                ServerMessage::DialogStarted(-1),
                ask(9001, vec![9101]),
                ServerMessage::Info { code: "055".into(), params: Some("1".into()) },
            ]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|11|102,0|10||500", "the step advances at once");
        assert_eq!(realm.handle(&mut bow, "DV").messages, vec![ServerMessage::DialogEnded]);

        realm.handle(&mut bow, "DC-2");
        assert_eq!(realm.handle(&mut bow, "DR9002|9102").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|11|102,0|10||500");

        assert_eq!(
            realm.handle(&mut bow, "DC-1").messages,
            vec![
                ServerMessage::DialogStarted(-1),
                ask(9001, vec![9101]),
                ServerMessage::Info { code: "055".into(), params: Some("1".into()) },
                ServerMessage::Info { code: "056".into(), params: Some("1".into()) },
            ]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+1;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|11|102,1|10||500");
        assert_eq!(realm.handle(&mut bow, "DV").messages, vec![ServerMessage::DialogEnded]);

        realm.handle(&mut bow, "DC-2");
        assert_eq!(realm.handle(&mut bow, "DR9002|9102").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QS1")), "QS1;0;0|11|102,1|10||500", "a finished quest stays");
    }

    #[test]
    fn the_seeded_incarnam_catalog_starts_172_and_marks_the_talk_objective() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.npcs = crate::npcs::Npcs::parse("1001:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        let mut bow = enter(&mut realm);
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }

        // The accept answer starts quest 172 on its first step.
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+172;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // Talking to 843 marks the talk objective; the defeat one stays open.
        let speech = ServerMessage::DialogQuestion { question: 3540, params: vec![], answers: vec![9101] };
        assert_eq!(
            realm.handle(&mut bow, "DC-1").messages,
            vec![
                ServerMessage::DialogStarted(-1),
                speech,
                ServerMessage::Info { code: "055".into(), params: Some("172".into()) },
            ]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+172;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS172")), "QS172;0;0|329|7130,0;713,1|||3548");
    }

    #[test]
    fn the_seeded_incarnam_catalog_starts_174_with_its_dialogue_question() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.npcs = crate::npcs::Npcs::parse("1001:250:2:847:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse("N847:3573\nQ3573::9101\nR9101:M174\n").unwrap();
        let mut bow = enter(&mut realm);
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }

        // The accept answer starts quest 174 on its first step.
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3573|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("174".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+174;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS174")), "QS174;0;0|333|1741,0;1742,0;1743,0;1744,0|||3573");
    }

    #[test]
    fn the_seeded_incarnam_catalog_starts_181_with_its_dialogue_question() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.npcs = crate::npcs::Npcs::parse("1001:250:2:856:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse("N856:3646\nQ3646::9101\nR9101:M181\n").unwrap();
        let mut bow = enter(&mut realm);
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }

        // The accept answer starts quest 181 on its first step.
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3646|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("181".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+181;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS181")), "QS181;0;0|343|745,0||342|3646");
    }

    #[test]
    fn the_seeded_incarnam_catalog_starts_183_with_its_dialogue_question() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.npcs = crate::npcs::Npcs::parse("1001:250:2:868:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse("N868:3706\nQ3706::9101\nR9101:M183\n").unwrap();
        let mut bow = enter(&mut realm);
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }

        // The accept answer starts quest 183 on its first step.
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3706|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("183".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+183;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS183")), "QS183;0;0|348|1831,0|||3706");
    }

    #[test]
    fn the_seeded_incarnam_catalog_starts_184_with_its_dialogue_question() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.npcs = crate::npcs::Npcs::parse("1001:250:2:869:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse("N869:3710\nQ3710::9101\nR9101:M184\n").unwrap();
        let mut bow = enter(&mut realm);
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }

        // The accept answer starts quest 184 on its first step.
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3710|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("184".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+184;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS184")), "QS184;0;0|349|1841,0;1842,0|||3710");
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_172_to_the_end() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // a monster group that includes model 973, the class monster of quest 172 (spec 31 §3, §11)
        let table = crate::monsters::Table::parse(
            "973:1:7001:100:a1120a:-1:501c1c:3\n9002:1:7002:120:ffffff:-1:-1:4\n",
            &format!("{map}:3:3:-1:8:973,1|9002,1\n"),
        )
        .unwrap()
        .with_sheets("973:1:3:50:6:3:10:0,0,0,0,0,0,0:\n9002:1:4:60:6:3:5:0,0,0,0,0,0,0:\n")
        .unwrap()
        .with_rewards("973:1:200:50:70\n9002:1:300:10:10\n")
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        // start 172 on its first step (the accept answer is covered by the seeded-start test)
        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 172), Some(329));
        assert_eq!(wrote(&realm.handle(&mut bow, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // win the fight alone against model 973
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");
        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
        for fighter in fight.fighters.iter_mut().filter(|f| f.team == 1) {
            fighter.life = 0;
        }
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(973)).expect("the monster");
        target.cell = monster_cell;
        target.life = 10;
        let won = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 973 alone marks the objective: {won:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");
        assert!(bow.fight.is_none(), "the fight is over");

        // NPC 843 joins the map; talking to it marks the talk objective, completes the step and pays 105 XP
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Bow").expect("Bow").xp.unwrap_or(0);
        let paid = realm.handle(&mut bow, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+172;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS172")), "QS172;0;0|329|7130,1;713,1|||3548");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the character is at least level 2: {}", hero.level);
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_172_fight_with_a_real_spell() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // a single monster group with model 973, the class monster of quest 172, carrying a real (low) life the
        // low-level spell has to take down, instead of a state override (spec 31 §3, §11)
        let table =
            crate::monsters::Table::parse("973:1:7001:100:a1120a:-1:501c1c:3\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:3:5:6:3:10:0,0,0,0,0,0,0:\n")
                .unwrap()
                .with_rewards("973:1:200:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 172), Some(329));

        // start the fight and take a place in it
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");

        // the monster is next to the character and the low-level spell takes its real life down: the fight ends (GE)
        // with no override of the monster's life
        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(973)).expect("the monster");
        target.cell = monster_cell;
        let won = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the real spell wins the fight: {won:?}"
        );
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 973 alone marks the objective: {won:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");
        assert!(bow.fight.is_none(), "the fight is over");

        // talking to 843 completes the quest and pays the 105 XP
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Bow").expect("Bow").xp.unwrap_or(0);
        let paid = realm.handle(&mut bow, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_172_fight_with_a_class_spell() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // a single monster group with model 973, the class monster of quest 172, carrying a real (low) life the class
        // spell has to take down in two casts, instead of a state override (spec 31 §3, §11). Its AI is the blank one
        // (0), so it does nothing on its turn and the low-level character is not hit back.
        let table =
            crate::monsters::Table::parse("973:1:7001:100:a1120a:-1:501c1c:0\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:3:6:6:3:10:0,0,0,0,0,0,0:\n")
                .unwrap()
                .with_rewards("973:1:200:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 2 (Bow's class), read from a populated table: 3 AP, range 1 to 6,
        // 4 of neutral damage — not the empty-table fallback of 10 — so the 6-life monster needs two casts (spec 43)
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 172), Some(329));

        // start the fight and take a place in it
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");

        // the monster is next to the character; the class spell takes 4 of its real 6 life, so it survives the first
        // cast (the empty-table fallback would take 10 and end the fight here)
        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(973)).expect("the monster");
        target.cell = monster_cell;
        let first = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 4-damage class spell leaves the 6-life monster alive: {first:?}"
        );
        let life = realm
            .fights
            .get(bow.fight.expect("the fight goes on"))
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| f.life)
            .expect("the monster");
        assert_eq!(life, 2, "the class spell took 4 of the monster's 6 life, not the fallback's 10: {first:?}");

        // the turn passes (the blank-AI monster does nothing) and comes back to the character with its AP restored
        let passed = realm.handle(&mut bow, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
            "the turn comes back to the character: {passed:?}"
        );

        // the second class cast takes the last 2 life: the fight ends (GE) with no override of the monster's life
        let won = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the second class spell wins the fight: {won:?}"
        );
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 973 alone marks the objective: {won:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");
        assert!(bow.fight.is_none(), "the fight is over");

        // talking to 843 completes the quest and pays the 105 XP
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Bow").expect("Bow").xp.unwrap_or(0);
        let paid = realm.handle(&mut bow, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_172_fight_with_the_test_class_spell() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // the spec's test class is 8 (spec 31 §2): a breed-8 character, not the breed-2 stand-in of the other tests, so
        // the class path is shown to be driven by the character's breed and its own starting spell
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        // the class monster of quest 172 (973) carries a real 9 life the class spell has to take down in three casts,
        // instead of a state override (spec 31 §3, §11). Its AI is the blank one (0), so it does nothing on its turn
        let table =
            crate::monsters::Table::parse("973:1:7001:100:a1120a:-1:501c1c:0\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:3:9:6:3:10:0,0,0,0,0,0,0:\n")
                .unwrap()
                .with_rewards("973:1:200:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 8 (the test class), read from a populated table: 3 AP, range 1 to 6,
        // 3 of neutral damage — not the empty-table fallback of 10 — so the 9-life monster needs three casts (spec 43)
        realm.spells.table = crate::spells::SpellTable::parse("15:1:3:1:6:0:100,3,3\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:15:1:1\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        let warrior_id = realm.characters.named("Warrior").expect("Warrior").id;
        assert_eq!(realm.quest_books.begin(warrior_id, 172), Some(329));

        // start the fight and take a place in it
        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut warrior, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        // the monster is next to the character; each class cast takes 3 of its real 9 life, so two casts leave it alive
        let monster_cell = grid.neighbor(mine, 1, true);
        let monster_life = |realm: &Realm, fight: FightId| {
            realm
                .fights
                .get(fight)
                .expect("the fight goes on")
                .fighters
                .iter()
                .find(|f| f.template == Some(973))
                .map(|f| f.life)
                .expect("the monster")
        };
        let fight_id = warrior.fight.expect("the fight goes on");
        {
            let fight = realm.fights.get_mut(fight_id).expect("the fight goes on");
            let target = fight.fighters.iter_mut().find(|f| f.template == Some(973)).expect("the monster");
            target.cell = monster_cell;
        }
        let first = realm.handle(&mut warrior, &format!("GA30015;{monster_cell}")).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 3-damage class spell leaves the 9-life monster alive: {first:?}"
        );
        assert_eq!(monster_life(&realm, fight_id), 6, "the class spell took 3 of the monster's 9 life: {first:?}");

        // the turn passes (the blank-AI monster does nothing) and comes back with its AP restored
        let passed = realm.handle(&mut warrior, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
            "the turn comes back to the character: {passed:?}"
        );

        let second = realm.handle(&mut warrior, &format!("GA30015;{monster_cell}")).messages;
        assert!(
            !second.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the second class spell still leaves the monster alive: {second:?}"
        );
        assert_eq!(monster_life(&realm, fight_id), 3, "two casts took 6 of the monster's 9 life: {second:?}");

        let passed = realm.handle(&mut warrior, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
            "the turn comes back again: {passed:?}"
        );

        // the third class cast takes the last 3 life: the fight ends (GE) with no override of the monster's life
        let won = realm.handle(&mut warrior, &format!("GA30015;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the third class spell wins the fight: {won:?}"
        );
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 973 alone marks the objective: {won:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut warrior, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");
        assert!(warrior.fight.is_none(), "the fight is over");

        // talking to 843 completes the quest and pays the 105 XP
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Warrior").expect("Warrior").xp.unwrap_or(0);
        let paid = realm.handle(&mut warrior, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Warrior").expect("Warrior");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_172_fight_with_the_test_class_against_a_monster_that_fights_back() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // the spec's test class is 8 (spec 31 §2): a breed-8 character fights with its own starting spell, and the
        // class monster of quest 172 (973) has a real AI (ia 1) with its own low spell, so it takes its turn instead
        // of the blank one (0) — the low-level character survives the monster's turns and wins with no life override
        // (spec 31 §3, §11; spec 44)
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table =
            crate::monsters::Table::parse("973:1:7001:100:a1120a:-1:501c1c:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:3:9:6:3:10:0,0,0,0,0,0,0:8@1\n")
                .unwrap()
                .with_rewards("973:1:200:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 8 (the test class), 3 AP, range 1 to 6, 3 of neutral damage, and the
        // monster's own spell (type 0, attack) that does 1 of damage, so the low-level character is not brought to 0
        realm.spells.table = crate::spells::SpellTable::parse("15:1:3:1:6:0:100,3,3\n8:1:3:1:6:0:100,1,1\n")
            .unwrap()
            .with_types("15:0\n8:0\n")
            .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:15:1:1\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        let warrior_id = realm.characters.named("Warrior").expect("Warrior").id;
        assert_eq!(realm.quest_books.begin(warrior_id, 172), Some(329));

        // start the fight and take a place in it
        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut warrior, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        // the monster is next to the character; each class cast takes 3 of its real 9 life, so two casts leave it alive
        let monster_cell = grid.neighbor(mine, 1, true);
        let monster_life = |realm: &Realm, fight: FightId| {
            realm
                .fights
                .get(fight)
                .expect("the fight goes on")
                .fighters
                .iter()
                .find(|f| f.template == Some(973))
                .map(|f| f.life)
                .expect("the monster")
        };
        // the monster may step away on its turn; put it back next to the character before each cast (its cell only,
        // never its life) so the range-1 class spell reaches it
        let place_monster = |realm: &mut Realm, fight: FightId| {
            let fight = realm.fights.get_mut(fight).expect("the fight goes on");
            let target = fight.fighters.iter_mut().find(|f| f.template == Some(973)).expect("the monster");
            target.cell = monster_cell;
        };
        let fight_id = warrior.fight.expect("the fight goes on");
        let life_before = realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(i64::MAX);

        place_monster(&mut realm, fight_id);
        let first = realm.handle(&mut warrior, &format!("GA30015;{monster_cell}")).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 3-damage class spell leaves the 9-life monster alive: {first:?}"
        );
        assert_eq!(monster_life(&realm, fight_id), 6, "the class spell took 3 of the monster's 9 life: {first:?}");

        // the turn passes and the monster plays on its own (ia 1); the turn comes back and the character survives
        let passed = realm.handle(&mut warrior, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id != 1)),
            "the monster took its turn: {passed:?}"
        );
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
            "the turn comes back to the character: {passed:?}"
        );
        let life_after = realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(i64::MAX);
        assert!(
            life_after > 0 && life_after <= life_before,
            "the low-level character survives the monster's turn ({life_before} -> {life_after})"
        );

        place_monster(&mut realm, fight_id);
        let second = realm.handle(&mut warrior, &format!("GA30015;{monster_cell}")).messages;
        assert!(
            !second.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the second class spell still leaves the monster alive: {second:?}"
        );
        assert_eq!(monster_life(&realm, fight_id), 3, "two casts took 6 of the monster's 9 life: {second:?}");

        let passed = realm.handle(&mut warrior, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id != 1)),
            "the monster took its second turn: {passed:?}"
        );
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
            "the turn comes back again: {passed:?}"
        );
        assert!(
            realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(i64::MAX) > 0,
            "the low-level character is still alive after two monster turns"
        );

        // the third class cast takes the last 3 life: the fight ends (GE) with no override of the monster's life
        place_monster(&mut realm, fight_id);
        let won = realm.handle(&mut warrior, &format!("GA30015;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the third class spell wins the fight: {won:?}"
        );
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 973 alone marks the objective: {won:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut warrior, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");
        assert!(warrior.fight.is_none(), "the fight is over");

        // talking to 843 completes the quest and pays the 105 XP
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Warrior").expect("Warrior").xp.unwrap_or(0);
        let paid = realm.handle(&mut warrior, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Warrior").expect("Warrior");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
    }

    /// Whether the push of spell 143 from `from` onto the foe on `foe` is blocked: the one cell beyond the foe is off
    /// the map, not walkable, or held by a living fighter (the fight's push of one cell).
    fn push_143_blocked(
        fighters: &[crate::fight::Fighter],
        grid: &retro_game::grid::Grid,
        from: i32,
        foe: i32,
    ) -> bool {
        let Some(d) = [1u8, 3, 5, 7].into_iter().find(|&d| grid.neighbor(from, d, true) == foe) else { return false };
        let beyond = grid.neighbor(foe, d, true);
        beyond < 0 || !grid.walkable(beyond, true) || fighters.iter().any(|f| f.life > 0 && f.cell == beyond)
    }

    /// One fight step toward `foe` that the character can pay with `mp`, closer than `from` (spec 41 §4k).
    fn fight_step(
        grid: &retro_game::grid::Grid,
        occupied: &HashSet<i32>,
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
            let options = PathOptions { in_fight: true, occupied: occupied.clone(), max_steps: Some(mp as usize) };
            let Some(cells) = find_path(grid, from, cell, &options) else { continue };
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
        compress(grid, from, &cells, true)
    }

    #[test]
    fn the_test_class_walks_the_fight_grid_to_the_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973 and the level-1 spell of breed 8, as the tables write them (spec 31 §2, §3; spec 41 §4l, §4m;
        // spec 44 §1). The monster line has eight fields, so its AI stays 0. The character walks the fight grid.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        let warrior_id = realm.characters.named("Warrior").expect("Warrior").id;
        assert_eq!(realm.quest_books.begin(warrior_id, 172), Some(329));

        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
        for _ in 0..40 {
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
                let pushed = push_143_blocked(
                    &realm.fights.get(fight_id).expect("the fight goes on").fighters,
                    &grid,
                    mine,
                    foe,
                );
                let cast = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                // blocked push: (8 + 1d8 * 5/50) * 1 cell = 8.1 to 8.8, which is 8 after the truncation at level 5
                let expected = (life - 1 - if pushed { 8 } else { 0 }).max(0);
                assert_eq!(
                    now, expected,
                    "spell 143 takes 1 of the sheet's life, and 8 more when its push is blocked: {cast:?}"
                );
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        assert!(realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(0) > 0, "the character is alive");

        let won = realm.handle(&mut warrior, "QS172");
        assert_eq!(wrote(&won), "QS172;0;0|329|7130,1;713,0|||3548");
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Warrior").expect("Warrior").xp.unwrap_or(0);
        let paid = realm.handle(&mut warrior, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Warrior").expect("Warrior");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
    }

    #[test]
    fn the_level_3_character_climbs_to_level_4_by_beating_the_973_forty_eight_times() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // Same sheet, spell and table lines as the walk to the 973 above (spec 31 §2, §3, §52; spec 41 §4l, §4m).
        // The level table is the real one (spec 41 §4n: level 3 at 650, level 4 at 1500). Experience = floor((1 + wisdom/100) x
        // (0,5 + 0,6) x group factor x group XP, with wisdom = level/2, the group factor 1/3 (the 973 is level 1 against
        // a level 3 character: the ratio of the sums is 3) and 50 XP for the 973 (`973:1:50:50:70`): 1,015 x 1,1 x 50 / 3
        // = 18,6, floored to 18 XP a fight. From the 650 XP of level 3 to the 1500 of level 4 is 850 XP: 47 fights give 846
        // (1496 XP, still level 3), 48 give 864 (1514 XP, level 4). So exactly 48 fights.
        // The map line fixes the group on cell -1 with no time, so by spec 41 §21 it never comes back on its own. Between
        // fights the test puts it back by calling the server's respawn at the end of time (`respawn_groups`); the cell is
        // drawn by the server, not by the test.
        realm.characters = Characters::parse("conta:Eden:8:0:3:-1:-1:-1\n").unwrap();
        let eden = realm.characters.named("Eden").expect("Eden").id;
        realm.characters.get_mut(eden).unwrap().xp = Some(650);
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut eden_session = log_in(&mut realm, 1);
        realm.handle(&mut eden_session, "GI");
        assert_eq!(realm.characters.named("Eden").expect("Eden").level, 3);

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut fights = 0;
        while realm.characters.named("Eden").expect("Eden").level < 4 {
            assert!(fights < 48, "the 48th fight is the last one");
            // The cell the group came back on is the one the server kept (spec 41 §25).
            let group = realm
                .presence
                .group_cell(map, crate::monsters::GROUP_ID)
                .or_else(|| {
                    let generation = realm.presence.group_generation(map, crate::monsters::GROUP_ID);
                    let npcs = crate::npcs::Npcs::default();
                    realm.monsters.group(map, 0, generation, &realm.maps, &npcs).map(|g| g.cell)
                })
                .expect("the group is on the map");
            let now_cell = realm.place_of(eden.0).map_or(from, |place| place.1);
            realm.handle(&mut eden_session, &format!("GA001{}", walk_to(&grid, now_cell, group)));
            let fought = realm.handle(&mut eden_session, &format!("GKK{}", fights + 1)).messages;
            let places = fought
                .iter()
                .find_map(|m| match m {
                    ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
            let fight_id = eden_session.fight.expect("the fight goes on");
            let foe_cell = snapshot(&realm, fight_id).2;
            let mine = join_places(&places)
                .into_iter()
                .filter(|cell| *cell != foe_cell)
                .max_by_key(|cell| grid.distance(*cell, foe_cell))
                .expect("a cell of the team");
            realm.handle(&mut eden_session, &format!("Gp{mine}"));
            realm.handle(&mut eden_session, "GR1");
            for _ in 0..40 {
                let Some(fight_id) = eden_session.fight else { break };
                let (mine, mp, foe, _, occupied) = snapshot(&realm, fight_id);
                if grid.distance(mine, foe) != 1 {
                    let path = fight_step(&grid, &occupied, mine, foe, mp)
                        .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                    realm.handle(&mut eden_session, &format!("GA001{path}"));
                }
                let Some(fight_id) = eden_session.fight else { break };
                let (mine, _, foe, _, _) = snapshot(&realm, fight_id);
                if grid.distance(mine, foe) == 1 {
                    realm.handle(&mut eden_session, &format!("GA300143;{foe}"));
                }
                if eden_session.fight.is_some() {
                    realm.handle(&mut eden_session, "Gt");
                }
            }
            assert!(eden_session.fight.is_none(), "fight {} is over", fights + 1);
            fights += 1;
            let xp = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
            assert_eq!(xp, 650 + 18 * fights, "18 XP for each of the {fights} wins");
            let npcs = crate::npcs::Npcs::default();
            let back = respawn_groups(u64::MAX, &realm.monsters, &realm.maps, &npcs, &mut realm.presence);
            assert_eq!(back, vec![(map, crate::monsters::GROUP_ID)], "the group is put back on the map");
        }
        assert_eq!(fights, 48, "48 fights of 18 XP: 864 XP above 650 is over the 1500 of level 4, 846 is not");
        assert_eq!(realm.characters.named("Eden").expect("Eden").level, 4);
    }

    /// Levels a fresh level-3 breed-8 character by solo 973 fights (the XP rule of spec 41 §4n), spends the capital on
    /// vitality (`AB11`, spec 42 §3) and one spell point on spell 143 (`SB143`, spec 41 §4l), then fights the four-monster
    /// group of map 10295 (spec 31 §3, §15; spec 41 §4l, §4m; spec 44 §1). Returns whether the character won it.
    /// The level table is the pack's real one, levels 1 to 8 of `experiencia.txt` (spec 41 §4n); the character starts at the
    /// 650 XP floor of level 3.
    fn wins_the_10295_group_at_level(target: u32) -> Option<bool> {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        realm.characters = Characters::parse("conta:Eden:8:0:3:-1:-1:-1\n").unwrap();
        let eden = realm.characters.named("Eden").expect("Eden").id;
        // The gap of levels (a level 1 monster against a level 3 or more character) shrinks the share to a third or less
        // (spec 42), so the climb starts 300 XP under the floor of the target level to keep the fights few.
        let floors = [(4, 1500), (5, 2800), (6, 4800), (7, 7300), (8, 10500)];
        let floor = floors.iter().find(|(level, _)| *level == target).map_or(650, |(_, xp)| *xp);
        realm.characters.get_mut(eden).unwrap().xp = Some((floor - 300).max(650));
        let sheets = "974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1\n973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n972:1:1:15:4:2:15:2,1,-5,-5,1,0,0:249@1,259@1\n982:1:1:10:4:3:0:-10,1,1,-5,2,2,2:213@1\n";
        let rewards = "974:1:50:50:70\n973:1:50:50:70\n972:1:50:50:70\n982:1:50:50:70\n";
        let solo =
            crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets(
                    sheets.split_inclusive('\n').filter(|l| l.starts_with("973:")).collect::<String>().as_str(),
                )
                .unwrap()
                .with_rewards("973:1:50:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&solo, &realm.maps, &crate::npcs::Npcs::default());
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n143:2:4:1:1:1:100,2,3|5,2,-1\n325:1:3:1:1:1:97,1,5\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n249:1:4:1:2:1:101,1,-1\n213:1:3:1:1:1:97,2,4\n",
        )
        .unwrap()
        .with_types("325:0\n250:0\n259:0\n249:0\n213:0\n")
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels =
            crate::experience::Levels::parse("1:0\n2:110\n3:650\n4:1500\n5:2800\n6:4800\n7:7300\n8:10500\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut eden_session = log_in(&mut realm, 1);
        realm.handle(&mut eden_session, "GI");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monsters: Vec<i32> =
                fight.fighters.iter().filter(|f| f.team == 1 && f.life > 0).map(|f| f.cell).collect();
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monsters, occupied)
        };
        // Fights the group on the map until the fight ends; the character takes the placement cell farthest from it.
        let fight_group = |realm: &mut Realm, session: &mut Session, number: u32| -> Vec<ServerMessage> {
            // The cell the group came back on is the one the server kept (spec 41 §25); the generation's own cell only
            // stands before it was ever won.
            let group = realm
                .presence
                .group_cell(map, crate::monsters::GROUP_ID)
                .or_else(|| {
                    let generation = realm.presence.group_generation(map, crate::monsters::GROUP_ID);
                    let npcs = crate::npcs::Npcs::default();
                    realm.monsters.group(map, 0, generation, &realm.maps, &npcs).map(|g| g.cell)
                })
                .expect("the group is on the map");
            let now_cell = realm.place_of(eden.0).map_or(from, |place| place.1);
            realm.handle(session, &format!("GA001{}", walk_to(&grid, now_cell, group)));
            let fought = realm.handle(session, &format!("GKK{number}")).messages;
            let places = fought
                .iter()
                .find_map(|m| match m {
                    ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
            let mine = join_places(&places)
                .into_iter()
                .max_by_key(|cell| grid.distance(*cell, group))
                .expect("a cell of the team");
            realm.handle(session, &format!("Gp{mine}"));
            realm.handle(session, "GR1");
            let mut ended: Vec<ServerMessage> = Vec::new();
            for _ in 0..400 {
                let Some(fight_id) = session.fight else { break };
                let (mine, mp, monsters, occupied) = snapshot(realm, fight_id);
                let Some(target) = monsters.iter().copied().min_by_key(|cell| grid.distance(mine, *cell)) else {
                    break;
                };
                if grid.distance(mine, target) != 1 {
                    if let Some(path) = fight_step(&grid, &occupied, mine, target, mp) {
                        realm.handle(session, &format!("GA001{path}"));
                    }
                }
                let Some(fight_id) = session.fight else { break };
                let (mine, _, monsters, _) = snapshot(realm, fight_id);
                if let Some(target) = monsters.iter().copied().find(|cell| grid.distance(mine, *cell) == 1) {
                    ended = realm.handle(session, &format!("GA300143;{target}")).messages;
                }
                if session.fight.is_some() {
                    ended = realm.handle(session, "Gt").messages;
                }
            }
            assert!(session.fight.is_none(), "the fight is over");
            ended
        };
        let mut fights = 0;
        while realm.characters.named("Eden").expect("Eden").level < target {
            assert!(fights < 200, "the climb to level {target} is bounded");
            fights += 1;
            let ended = fight_group(&mut realm, &mut eden_session, fights);
            if ended.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "034")) {
                // a fight lost during the climb stops it
                return None;
            }
            // the character recovers between the fights by the rule of spec 41 §15b: ten minutes standing (600 000 ms)
            realm.clock_ms += 600_000;
            let npcs = crate::npcs::Npcs::default();
            respawn_groups(u64::MAX, &realm.monsters, &realm.maps, &npcs, &mut realm.presence);
        }
        // all the capital on vitality, one spell point on 143 (level 2 is the only second line quoted for it)
        while realm.characters.named("Eden").expect("Eden").capital > 0 {
            realm.handle(&mut eden_session, "AB11");
        }
        realm.handle(&mut eden_session, "SB143");
        let group_table = crate::monsters::Table::parse(
            "974:1:1572:100:-1:-1:-1:1:1\n973:1:1571:100:-1:-1:-1:1:1\n972:1:1570:100:-1:-1:-1:1:1\n982:1:1564:100:-1:-1:-1:1:1\n",
            &format!("{map}:0:0:0:0::-1@974,1|973,1|972,1|982,1\n"),
        )
        .unwrap()
        .with_sheets(sheets)
        .unwrap()
        .with_rewards(rewards)
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&group_table, &realm.maps, &crate::npcs::Npcs::default());
        let ended = fight_group(&mut realm, &mut eden_session, fights + 1);
        assert!(ended.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "the fight ended: {ended:?}");
        Some(!ended.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "034")))
    }

    #[test]
    fn the_minimum_level_that_beats_the_10295_group_is_4() {
        // Level 3 loses the group (the test above). From level 4 up, the character that fought its way up by the 973 (spec 41
        // §4n), spent its 5 capital points on vitality and its spell point on 143 (spec 42 §3; spec 41 §4l) beats it: the
        // first level tried wins, so the minimum is 4 (spec 31 §15). Life and cells are never rewritten: between the fights
        // the character recovers by the rule of spec 41 §15b (the clock advances), so levels 5 to 8 win it too. The
        // group respawns on a free cell, never under the character (spec 41 §25).
        let results: Vec<(u32, Option<bool>)> =
            (4..=8).map(|level| (level, wins_the_10295_group_at_level(level))).collect();
        assert_eq!(results.iter().find(|(_, won)| *won == Some(true)).map(|(level, _)| *level), Some(4), "{results:?}");
        assert_eq!(
            results,
            [(4, Some(true)), (5, Some(true)), (6, Some(true)), (7, Some(true)), (8, Some(true))],
            "{results:?}"
        );
    }

    #[test]
    fn the_sheet_973_takes_its_turn_and_casts_259() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973 with the ninth field (ia 1, the reference server's IA for 973, spec 44 §1) and its real sheet
        // (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; spec 31 §3, fight data). The spell 259 is type 0 (attack) from
        // `feiticos-tipos.txt` (spec 44 §28), so the IA 1 attack list uses it (spec 44 §27, §29). Nothing here is a
        // number chosen in the test.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table =
            crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
                .unwrap()
                .with_rewards("973:1:50:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap()
        .with_types("259:0\n")
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        // walk to the group and start the fight
        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!(foe.2, 4, "4 AP");
        assert_eq!(foe.3, 2, "2 MP");
        assert_eq!(foe.4, 1, "the real AI (ia 1, the ninth field, spec 44 §1)");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        // the character takes the placement cell closest to the monster, so the monster reaches it in a few turns
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .min_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        // the character passes its turns without casting (so nothing pushes the monster away); the 973 walks to it and
        // casts 259 on its turn (spec 44 §1, §27; spec 31 §15)
        let hero_life = |realm: &Realm, fight: FightId| {
            realm.fights.get(fight).expect("the fight goes on").fighters.iter().find(|f| f.team == 0).map(|f| f.life)
        };
        let life_before = hero_life(&realm, fight_id).expect("the character");
        let mut cast_259 = false;
        for _ in 0..40 {
            if warrior.fight.is_none() {
                break;
            }
            let fight_id = warrior.fight.expect("the fight goes on");
            let passed = realm.handle(&mut warrior, "Gt").messages;
            if passed.iter().any(|m| {
                matches!(m, ServerMessage::GameAction { kind: 300, fields, .. }
                    if fields[1].starts_with("259,"))
            }) {
                cast_259 = true;
                let life_after = hero_life(&realm, fight_id).expect("the character");
                assert!(
                    life_after < life_before,
                    "the 259 took life off the character ({life_before} -> {life_after})"
                );
                break;
            }
        }
        assert!(cast_259, "the 973 took its turn and cast 259 on the character");
    }

    #[test]
    fn the_sheets_976_974_971_980_and_999_take_their_turn() {
        // The monsters 976, 974, 971 and 980 (quest 174, spec 31 §3, §14) and 999 (quest 188, spec 31 §3, §18)
        // carry the same IA the reference server gives the 973: IA 1 (the ninth field, spec 44 §1). One data line
        // per monster (its real sheet and low spell, spec 41 §4l, §4m; spec 44 §1); the test checks each one's turn.
        let run = |monster: u32, template: &str, sheet: &str, spells: &str, types: &str| {
            let (mut realm, grid, from, _group) = group_realm();
            let map = realm.start.0;
            realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
            let table = crate::monsters::Table::parse(template, &format!("{map}:0:0:0:0::-1@{monster},1\n"))
                .unwrap()
                .with_sheets(sheet)
                .unwrap()
                .with_rewards(&format!("{monster}:1:50:50:70\n"))
                .unwrap();
            realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
            let group =
                realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
            realm.spells.table = crate::spells::SpellTable::parse(spells).unwrap().with_types(types).unwrap();
            realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
            realm.levels = crate::experience::real_levels_1_to_20();
            let (tx, _rx) = std::sync::mpsc::channel();
            realm.presence.open(1, tx);
            let mut warrior = log_in(&mut realm, 1);
            realm.handle(&mut warrior, "GI");

            // walk to the group and start the fight
            realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
                .find(|f| f.template == Some(monster))
                .map(|f| (f.cell, f.ia))
                .unwrap_or_else(|| panic!("the monster {monster}"));
            assert_eq!(foe.1, 1, "the {monster} uses the real IA (ia 1, the ninth field, spec 44 §1)");
            // the character takes the placement cell closest to the monster (the monster's cell is not rewritten)
            let mine = join_places(&places)
                .into_iter()
                .filter(|cell| *cell != foe.0)
                .min_by_key(|cell| grid.distance(*cell, foe.0))
                .expect("a cell of the team");
            realm.handle(&mut warrior, &format!("Gp{mine}"));
            realm.handle(&mut warrior, "GR1");

            // the character passes its turns without casting; the monster takes its turn (spec 44 §1, §27; spec 31 §3)
            let mut took_turn = false;
            for _ in 0..40 {
                if warrior.fight.is_none() {
                    break;
                }
                let passed = realm.handle(&mut warrior, "Gt").messages;
                if passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id != 1)) {
                    took_turn = true;
                    break;
                }
            }
            assert!(took_turn, "the {monster} took its turn");
        };
        run(
            976,
            "976:1:1567:100:-1:-1:-1:5:1\n",
            "976:1:5:25:4:2:20:5,-9,-9,10,1,0,0:212@1,213@1\n",
            "212:1:3:1:5:1:101,1,-1|96,1,2\n213:1:3:1:1:1:97,2,4\n",
            "212:0\n213:0\n",
        );
        run(
            974,
            "974:1:1572:100:-1:-1:-1:1:1\n",
            "974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1\n",
            "325:1:3:1:1:1:97,1,5\n",
            "325:0\n",
        );
        run(
            971,
            "971:1:1566:100:-1:-1:-1:3:1\n",
            "971:1:3:20:5:3:10:0,0,0,0,0,1,1:247@1\n",
            "247:1:3:1:1:1:97,1,4\n",
            "247:0\n",
        );
        run(
            980,
            "980:1:1561:100:-1:-1:-1:4:1\n",
            "980:1:4:10:4:3:10:5,-10,5,-10,5,0,0:220@1,219@1\n",
            "220:1:4:1:1:1:100,2,5|101,1,-1|127,1,-1\n219:1:4:1:3:1:97,3,-1\n",
            "220:0\n219:0\n",
        );
        run(999, "999:1:1219:100:-1:-1:-1:1:1\n", "999:1:1:10:0:0:0:0,0,0,0,0,0,0:\n", "", "");
    }

    #[test]
    fn the_test_class_walks_the_fight_grid_to_the_976_and_marks_174() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 976, the first monster of quest 174, and the level-1 spell of breed 8, as the tables write them
        // (spec 31 §3, §14; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0.
        // Map 10338 lists 976,1 among the candidates and does not fix the cell. The character walks the fight grid.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse("976:1:1567:100:-1:-1:-1:5\n", &format!("{map}:0:0:0:0::-1@976,1\n"))
            .unwrap()
            .with_sheets("976:1:5:25:4:2:20:5,-9,-9,10,1,0,0:212@1,213@1\n")
            .unwrap()
            .with_rewards("976:1:200:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n212:1:3:1:5:1:101,1,-1|96,1,2\n213:1:3:1:1:1:97,2,4\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        let warrior_id = realm.characters.named("Warrior").expect("Warrior").id;
        assert_eq!(realm.quest_books.begin(warrior_id, 174), Some(333));

        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
            .find(|f| f.template == Some(976))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 25, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(212, 1), (213, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(976)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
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
                let pushed = push_143_blocked(
                    &realm.fights.get(fight_id).expect("the fight goes on").fighters,
                    &grid,
                    mine,
                    foe,
                );
                let cast = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                // blocked push: (8 + 1d8 * 5/50) * 1 cell = 8.1 to 8.8, which is 8 after the truncation at level 5
                let expected = (life - 1 - if pushed { 8 } else { 0 }).max(0);
                assert_eq!(
                    now, expected,
                    "spell 143 takes 1 of the sheet's life, and 8 more when its push is blocked: {cast:?}"
                );
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        assert!(realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(0) > 0, "the character is alive");

        let marked = realm.handle(&mut warrior, "QS174");
        assert_eq!(wrote(&marked), "QS174;0;0|333|1741,1;1742,0;1743,0;1744,0|||3573");
    }

    #[test]
    fn the_test_class_walks_the_fight_grid_to_the_974_and_marks_174() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 974, the second monster of quest 174, and the level-1 spell of breed 8, as the tables write them
        // (spec 31 §3, §14; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0.
        // Map 10288 lists 974,1 among the candidates and does not fix the cell. The character walks the fight grid.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse("974:1:1572:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@974,1\n"))
            .unwrap()
            .with_sheets("974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1\n")
            .unwrap()
            .with_rewards("974:1:80:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table =
            crate::spells::SpellTable::parse("143:1:4:1:1:1:100,1,2|5,1,-1\n325:1:3:1:1:1:97,1,5\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        let warrior_id = realm.characters.named("Warrior").expect("Warrior").id;
        assert_eq!(realm.quest_books.begin(warrior_id, 174), Some(333));

        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
            .find(|f| f.template == Some(974))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 10, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (3, 5, 0), "3 AP, 5 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(325, 1)], "the spell of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(974)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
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
                let cast = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                assert_eq!(now, life - 1, "spell 143 takes 1 of the sheet's life: {cast:?}");
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        assert!(realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(0) > 0, "the character is alive");

        let marked = realm.handle(&mut warrior, "QS174");
        assert_eq!(wrote(&marked), "QS174;0;0|333|1741,0;1742,1;1743,0;1744,0|||3573");
    }

    #[test]
    fn the_test_class_walks_the_fight_grid_to_the_971_and_marks_174() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 971, the third monster of quest 174, and the level-1 spell of breed 8, as the tables write them
        // (spec 31 §3, §14; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0.
        // Map 10277 lists 971,1 among the candidates and does not fix the cell. The character walks the fight grid.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse("971:1:1566:100:-1:-1:-1:3\n", &format!("{map}:0:0:0:0::-1@971,1\n"))
            .unwrap()
            .with_sheets("971:1:3:20:5:3:10:0,0,0,0,0,1,1:247@1\n")
            .unwrap()
            .with_rewards("971:1:100:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table =
            crate::spells::SpellTable::parse("143:1:4:1:1:1:100,1,2|5,1,-1\n247:1:3:1:1:1:97,1,4\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        let warrior_id = realm.characters.named("Warrior").expect("Warrior").id;
        assert_eq!(realm.quest_books.begin(warrior_id, 174), Some(333));

        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
            .find(|f| f.template == Some(971))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 20, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (5, 3, 0), "5 AP, 3 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(247, 1)], "the spell of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(971)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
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
                let pushed = push_143_blocked(
                    &realm.fights.get(fight_id).expect("the fight goes on").fighters,
                    &grid,
                    mine,
                    foe,
                );
                let cast = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                // blocked push: (8 + 1d8 * 5/50) * 1 cell = 8.1 to 8.8, which is 8 after the truncation at level 5
                let expected = (life - 1 - if pushed { 8 } else { 0 }).max(0);
                assert_eq!(
                    now, expected,
                    "spell 143 takes 1 of the sheet's life, and 8 more when its push is blocked: {cast:?}"
                );
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        assert!(realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(0) > 0, "the character is alive");

        let marked = realm.handle(&mut warrior, "QS174");
        assert_eq!(wrote(&marked), "QS174;0;0|333|1741,0;1742,0;1743,1;1744,0|||3573");
    }

    #[test]
    fn the_test_class_walks_the_fight_grid_to_the_980_and_marks_174() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 980, the fourth monster of quest 174, and the level-1 spell of breed 8, as the tables write them
        // (spec 31 §3, §14; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0.
        // Map 10303 lists 980,1 among the candidates and does not fix the cell. The character walks the fight grid.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse("980:1:1561:100:-1:-1:-1:4\n", &format!("{map}:0:0:0:0::-1@980,1\n"))
            .unwrap()
            .with_sheets("980:1:4:10:4:3:10:5,-10,5,-10,5,0,0:220@1,219@1\n")
            .unwrap()
            .with_rewards("980:1:150:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n220:1:4:1:1:1:100,2,5|101,1,-1|127,1,-1\n219:1:4:1:3:1:97,3,-1\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        let warrior_id = realm.characters.named("Warrior").expect("Warrior").id;
        assert_eq!(realm.quest_books.begin(warrior_id, 174), Some(333));

        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
            .find(|f| f.template == Some(980))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 10, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 3, 0), "4 AP, 3 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(220, 1), (219, 1)], "the spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(980)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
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
                let cast = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                assert_eq!(now, life - 1, "spell 143 takes 1 of the sheet's life: {cast:?}");
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        assert!(realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(0) > 0, "the character is alive");

        let marked = realm.handle(&mut warrior, "QS174");
        assert_eq!(wrote(&marked), "QS174;0;0|333|1741,0;1742,0;1743,0;1744,1|||3573");
    }

    #[test]
    fn the_test_class_walks_the_fight_grid_to_the_972_and_wins() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 972, and the level-1 spell of breed 8, as the tables write them
        // (spec 31 §3, §15; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0.
        // Map 10295 lists 972,1 among the candidates and does not fix the cell. The character walks the fight grid.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse("972:1:1570:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@972,1\n"))
            .unwrap()
            .with_sheets("972:1:1:15:4:2:15:2,1,-5,-5,1,0,0:249@1,259@1\n")
            .unwrap()
            .with_rewards("972:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n249:1:4:1:2:1:101,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
            .find(|f| f.template == Some(972))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(249, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(972)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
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
                let pushed = push_143_blocked(
                    &realm.fights.get(fight_id).expect("the fight goes on").fighters,
                    &grid,
                    mine,
                    foe,
                );
                let cast = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                // blocked push: (8 + 1d8 * 5/50) * 1 cell = 8.1 to 8.8, which is 8 after the truncation at level 5
                let expected = (life - 1 - if pushed { 8 } else { 0 }).max(0);
                assert_eq!(
                    now, expected,
                    "spell 143 takes 1 of the sheet's life, and 8 more when its push is blocked: {cast:?}"
                );
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        assert!(realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(0) > 0, "the character is alive");
    }

    #[test]
    fn the_test_class_walks_the_fight_grid_to_the_982_and_wins() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 982, and the level-1 spell of breed 8, as the tables write them
        // (spec 31 §3, §15; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0.
        // Map 10295 lists 982,1 among the candidates and does not fix the cell. The character walks the fight grid.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse("982:1:1564:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@982,1\n"))
            .unwrap()
            .with_sheets("982:1:1:10:4:3:0:-10,1,1,-5,2,2,2:213@1\n")
            .unwrap()
            .with_rewards("982:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table =
            crate::spells::SpellTable::parse("143:1:4:1:1:1:100,1,2|5,1,-1\n213:1:3:1:1:1:97,2,4\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
            .find(|f| f.template == Some(982))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 10, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 3, 0), "4 AP, 3 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(213, 1)], "the spell of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(982)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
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
                let cast = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                assert_eq!(now, life - 1, "spell 143 takes 1 of the sheet's life: {cast:?}");
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        assert!(realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(0) > 0, "the character is alive");
    }

    #[test]
    fn the_test_class_walks_the_fight_grid_to_the_984_and_wins() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 984, and the level-1 spell of breed 8, as the tables write them
        // (spec 31 §3, §15; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0.
        // Map 10286 lists 984,1 among the candidates and does not fix the cell. The character walks the fight grid.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table =
            crate::monsters::Table::parse("984:1:1573:100:-1:-1:-1:10\n", &format!("{map}:0:0:0:0::-1@984,1\n"))
                .unwrap()
                .with_sheets("984:1:10:80:6:4:35:2,2,-10,-10,2,32,32:202@1,253@1\n")
                .unwrap()
                .with_rewards("984:1:900:50:90\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n202:1:4:1:1:1:100,4,9\n253:1:3:1:5:1:112,6,15\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
            .find(|f| f.template == Some(984))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 80, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (6, 4, 0), "6 AP, 4 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(202, 1), (253, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(984)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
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
                let pushed = push_143_blocked(
                    &realm.fights.get(fight_id).expect("the fight goes on").fighters,
                    &grid,
                    mine,
                    foe,
                );
                let cast = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                // blocked push: (8 + 1d8 * 5/50) * 1 cell = 8.1 to 8.8, which is 8 after the truncation at level 5
                let expected = (life - 1 - if pushed { 8 } else { 0 }).max(0);
                assert_eq!(
                    now, expected,
                    "spell 143 takes 1 of the sheet's life, and 8 more when its push is blocked: {cast:?}"
                );
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        assert!(realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(0) > 0, "the character is alive");
    }

    #[test]
    fn the_test_class_walks_the_fight_grid_to_the_999_and_wins_188() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 999, the monster of quest 188, and the level-1 spell of breed 8, as the tables write them
        // (spec 31 §3, §18; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0.
        // The sheet has 10 life, 0 AP, 0 MP and no spells. Map 10327 is not in grupos-mapas.txt. The character walks.
        realm.characters = Characters::parse("conta:Warrior:8:0:5:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse("999:1:1219:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@999,1\n"))
            .unwrap()
            .with_sheets("999:1:1:10:0:0:0:0,0,0,0,0,0,0:\n")
            .unwrap()
            .with_rewards("999:1:0:0:0\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table = crate::spells::SpellTable::parse("143:1:4:1:1:1:100,1,2|5,1,-1\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.dialogs = Dialogs::parse("N876:3771\nQ3771::9101\nR9101:M188\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        let warrior_id = realm.characters.named("Warrior").expect("Warrior").id;
        assert_eq!(realm.quest_books.begin(warrior_id, 188), Some(358));

        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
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
            .find(|f| f.template == Some(999))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 10, "the sheet's life, not a life chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (0, 0, 0), "0 AP, 0 MP, and no AI field on the monster line");
        assert!(foe.5.is_empty(), "the grade lists no spells");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(999)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
        let mut ended: Vec<ServerMessage> = Vec::new();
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
                let cast = realm.handle(&mut warrior, &format!("GA300143;{foe}")).messages;
                if warrior.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    ended = cast;
                    break;
                }
                let now = snapshot(&realm, warrior.fight.expect("the fight goes on")).3;
                assert_eq!(now, life - 1, "spell 143 takes 1 of the sheet's life: {cast:?}");
            }
            if warrior.fight.is_some() {
                realm.handle(&mut warrior, "Gt");
            }
        }
        assert!(walked, "the character reached the monster by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        assert!(realm.characters.named("Warrior").expect("Warrior").life.unwrap_or(0) > 0, "the character is alive");

        // the fight was the last objective: the step is done, the quest is finished and the 25 XP are paid right away
        let at = |message: &ServerMessage| ended.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("188".into()) }).is_some(), "{ended:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("188".into()) }).is_some(), "{ended:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("25".into()) }).is_some(), "{ended:?}");
        assert_eq!(wrote(&realm.handle(&mut warrior, "QL")), "QL+188;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut warrior, "QS188")), "QS188;0;0|358|778,1|||3771");
        let hero = realm.characters.named("Warrior").expect("Warrior");
        assert_eq!(hero.xp, Some(xp_after_fight(&ended) + 25), "the 25 XP of the reward are added to the fight's");
    }

    #[test]
    fn the_test_class_walks_the_fight_grid_to_the_10295_group_and_loses() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of the four monsters of map 10295, as the tables write them
        // (spec 31 §3, §15; spec 41 §4l, §4m; spec 44 §1). On the reference server each
        // carries IA 1 (the ninth field, spec 44 §1; spec 31 §3, fight data), so the four move
        // and cast on their turn. Map 10295 does not fix the cell.
        realm.characters = Characters::parse("conta:Warrior:8:0:1:-1:-1:-1\n").unwrap();
        let table = crate::monsters::Table::parse(
            "974:1:1572:100:-1:-1:-1:1:1\n973:1:1571:100:-1:-1:-1:1:1\n972:1:1570:100:-1:-1:-1:1:1\n982:1:1564:100:-1:-1:-1:1:1\n",
            &format!("{map}:0:0:0:0::-1@974,1|973,1|972,1|982,1\n"),
        )
        .unwrap()
        .with_sheets(
            "974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1\n973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n972:1:1:15:4:2:15:2,1,-5,-5,1,0,0:249@1,259@1\n982:1:1:10:4:3:0:-10,1,1,-5,2,2,2:213@1\n",
        )
        .unwrap()
        .with_rewards("974:1:50:50:70\n973:1:50:50:70\n972:1:50:50:70\n982:1:50:50:70\n")
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n325:1:3:1:1:1:97,1,5\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n249:1:4:1:2:1:101,1,-1\n213:1:3:1:1:1:97,2,4\n",
        )
        .unwrap()
        .with_types("325:0\n250:0\n259:0\n249:0\n213:0\n")
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut warrior = log_in(&mut realm, 1);
        realm.handle(&mut warrior, "GI");

        realm.handle(&mut warrior, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut warrior, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = warrior.fight.expect("the fight goes on");
        // the four monsters, with the life of their sheets (not a life chosen in the test)
        let lives: Vec<(u32, i64)> = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .filter(|f| f.team == 1)
            .map(|f| (f.template.expect("a monster"), f.life))
            .collect();
        assert_eq!(lives.len(), 4, "the four monsters of the group: {lives:?}");
        assert_eq!(lives.iter().find(|(m, _)| *m == 974).map(|(_, l)| *l), Some(10), "the 974's sheet life");
        assert_eq!(lives.iter().find(|(m, _)| *m == 973).map(|(_, l)| *l), Some(15), "the 973's sheet life");
        assert_eq!(lives.iter().find(|(m, _)| *m == 972).map(|(_, l)| *l), Some(15), "the 972's sheet life");
        assert_eq!(lives.iter().find(|(m, _)| *m == 982).map(|(_, l)| *l), Some(10), "the 982's sheet life");
        // the character takes the placement cell farthest from the group (the monsters' cells are not rewritten)
        let mine = join_places(&places)
            .into_iter()
            .max_by_key(|cell| grid.distance(*cell, group))
            .expect("a cell of the team");
        realm.handle(&mut warrior, &format!("Gp{mine}"));
        realm.handle(&mut warrior, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monsters: Vec<i32> =
                fight.fighters.iter().filter(|f| f.team == 1 && f.life > 0).map(|f| f.cell).collect();
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monsters, occupied)
        };
        let mut walked = false;
        let mut ended: Vec<ServerMessage> = Vec::new();
        for _ in 0..400 {
            if warrior.fight.is_none() {
                break;
            }
            {
                let fight_id = warrior.fight.expect("the fight goes on");
                let (mine, mp, monsters, occupied) = snapshot(&realm, fight_id);
                if monsters.is_empty() {
                    break;
                }
                let target =
                    monsters.iter().copied().min_by_key(|cell| grid.distance(mine, *cell)).expect("a living monster");
                if grid.distance(mine, target) != 1 {
                    if let Some(path) = fight_step(&grid, &occupied, mine, target, mp) {
                        let moved = realm.handle(&mut warrior, &format!("GA001{path}")).messages;
                        assert!(
                            moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                            "the character walks the fight grid: {moved:?}"
                        );
                        walked = true;
                    }
                }
            }
            if warrior.fight.is_none() {
                break;
            }
            {
                let fight_id = warrior.fight.expect("the fight goes on");
                let (mine, _, monsters, _) = snapshot(&realm, fight_id);
                if let Some(target) = monsters
                    .iter()
                    .copied()
                    .filter(|cell| grid.distance(mine, *cell) == 1)
                    .min_by_key(|cell| grid.distance(mine, *cell))
                {
                    ended = realm.handle(&mut warrior, &format!("GA300143;{target}")).messages;
                }
            }
            if warrior.fight.is_some() {
                ended = realm.handle(&mut warrior, "Gt").messages;
            }
        }
        assert!(walked, "the character reached the monsters by walking");
        assert!(warrior.fight.is_none(), "the fight is over");
        // the level-1 character lost: the loss took the ten energy of its level and left it one life (spec 41 §15)
        assert!(ended.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "the fight ended: {ended:?}");
        assert!(
            ended.iter().any(|m| *m == ServerMessage::Info { code: "034".into(), params: Some("10".into()) }),
            "the loss is said: {ended:?}"
        );
        let hero = realm.characters.named("Warrior").expect("Warrior");
        assert_eq!(hero.energy, 9990, "the lost fight took the ten energy of level 1");
        assert_eq!(hero.life, Some(1), "a loser with energy keeps one point of life");
    }

    #[test]
    fn the_chain_end_character_walks_the_fight_grid_to_the_10295_group_and_loses() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // the same four monsters of map 10295, grade 1, with IA 1 on the reference server
        // (spec 31 §3, §15; spec 41 §4l, §4m; spec 44 §1). Map 10295 does not fix the cell.
        // The character is the one that ends the eleven-quest chain: breed 8, level 3, the 50
        // life left from its level-1 first fight and 6 PA (spec 31 §3; spec 41 §4m, §4n) — a
        // level-up does not refill life and PA only rises at level 100, so it fights with the
        // same 50 life and 6 PA it had at level 1.
        realm.characters = Characters::parse("conta:Eden:8:0:3:-1:-1:-1\n").unwrap();
        let eden = realm.characters.named("Eden").expect("Eden").id;
        realm.characters.get_mut(eden).unwrap().life = Some(50);
        let table = crate::monsters::Table::parse(
            "974:1:1572:100:-1:-1:-1:1:1\n973:1:1571:100:-1:-1:-1:1:1\n972:1:1570:100:-1:-1:-1:1:1\n982:1:1564:100:-1:-1:-1:1:1\n",
            &format!("{map}:0:0:0:0::-1@974,1|973,1|972,1|982,1\n"),
        )
        .unwrap()
        .with_sheets(
            "974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1\n973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n972:1:1:15:4:2:15:2,1,-5,-5,1,0,0:249@1,259@1\n982:1:1:10:4:3:0:-10,1,1,-5,2,2,2:213@1\n",
        )
        .unwrap()
        .with_rewards("974:1:50:50:70\n973:1:50:50:70\n972:1:50:50:70\n982:1:50:50:70\n")
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n325:1:3:1:1:1:97,1,5\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n249:1:4:1:2:1:101,1,-1\n213:1:3:1:1:1:97,2,4\n",
        )
        .unwrap()
        .with_types("325:0\n250:0\n259:0\n249:0\n213:0\n")
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        // the save point is another map of the realm (Incarnam, outside any dungeon): the loser goes back to it
        // (spec 41 §22, item 3, with the energy of §15)
        let save = map + 1;
        realm.maps = MapIndex::with(&[(map, "synthetic", "ab"), (save, "synthetic", "")]);
        for m in [map, save] {
            realm.maps.set_grid(m, grid.clone());
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut eden = log_in(&mut realm, 1);
        let eden_id = realm.characters.named("Eden").expect("Eden").id;
        realm.characters.set_save_point(eden_id, (save, 77));
        realm.handle(&mut eden, "GI");

        realm.handle(&mut eden, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut eden, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = eden.fight.expect("the fight goes on");
        // the four monsters, with the life of their sheets (not a life chosen in the test)
        let lives: Vec<(u32, i64)> = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .filter(|f| f.team == 1)
            .map(|f| (f.template.expect("a monster"), f.life))
            .collect();
        assert_eq!(lives.len(), 4, "the four monsters of the group: {lives:?}");
        assert_eq!(lives.iter().find(|(m, _)| *m == 974).map(|(_, l)| *l), Some(10), "the 974's sheet life");
        assert_eq!(lives.iter().find(|(m, _)| *m == 973).map(|(_, l)| *l), Some(15), "the 973's sheet life");
        assert_eq!(lives.iter().find(|(m, _)| *m == 972).map(|(_, l)| *l), Some(15), "the 972's sheet life");
        assert_eq!(lives.iter().find(|(m, _)| *m == 982).map(|(_, l)| *l), Some(10), "the 982's sheet life");
        // the character takes the placement cell farthest from the group (the monsters' cells are not rewritten)
        let mine = join_places(&places)
            .into_iter()
            .max_by_key(|cell| grid.distance(*cell, group))
            .expect("a cell of the team");
        realm.handle(&mut eden, &format!("Gp{mine}"));
        realm.handle(&mut eden, "GR1");

        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monsters: Vec<i32> =
                fight.fighters.iter().filter(|f| f.team == 1 && f.life > 0).map(|f| f.cell).collect();
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monsters, occupied)
        };
        let mut walked = false;
        let mut ended: Vec<ServerMessage> = Vec::new();
        for _ in 0..400 {
            if eden.fight.is_none() {
                break;
            }
            {
                let fight_id = eden.fight.expect("the fight goes on");
                let (mine, mp, monsters, occupied) = snapshot(&realm, fight_id);
                if monsters.is_empty() {
                    break;
                }
                let target =
                    monsters.iter().copied().min_by_key(|cell| grid.distance(mine, *cell)).expect("a living monster");
                if grid.distance(mine, target) != 1 {
                    if let Some(path) = fight_step(&grid, &occupied, mine, target, mp) {
                        let moved = realm.handle(&mut eden, &format!("GA001{path}")).messages;
                        assert!(
                            moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                            "the character walks the fight grid: {moved:?}"
                        );
                        walked = true;
                    }
                }
            }
            if eden.fight.is_none() {
                break;
            }
            {
                let fight_id = eden.fight.expect("the fight goes on");
                let (mine, _, monsters, _) = snapshot(&realm, fight_id);
                if let Some(target) = monsters
                    .iter()
                    .copied()
                    .filter(|cell| grid.distance(mine, *cell) == 1)
                    .min_by_key(|cell| grid.distance(mine, *cell))
                {
                    ended = realm.handle(&mut eden, &format!("GA300143;{target}")).messages;
                }
            }
            if eden.fight.is_some() {
                ended = realm.handle(&mut eden, "Gt").messages;
            }
        }
        assert!(walked, "the character reached the monsters by walking");
        assert!(eden.fight.is_none(), "the fight is over");
        // the level-3 character lost: the loss took the thirty energy of its level and left it one life (spec 41 §15)
        assert!(ended.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "the fight ended: {ended:?}");
        assert!(
            ended.iter().any(|m| *m == ServerMessage::Info { code: "034".into(), params: Some("30".into()) }),
            "the loss is said: {ended:?}"
        );
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.energy, 9970, "the lost fight took the thirty energy of level 3");
        assert_eq!(hero.life, Some(1), "a loser with energy keeps one point of life");
        assert!(
            ended.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == save)),
            "the map of the save point is sent: {ended:?}"
        );
        assert_eq!(realm.place_of(eden_id.0), Some((save, 77)), "the loser stands on its save point");
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_172_fight_against_a_monster_that_fights_back() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // the class monster of quest 172 with a real AI (ia 1): it moves and casts on its turn instead of the blank
        // one (0), so the low-level character wins while the monster fights back (spec 31 §3, §11; spec 44)
        let table =
            crate::monsters::Table::parse("973:1:7001:100:a1120a:-1:501c1c:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:3:6:6:3:10:0,0,0,0,0,0,0:8@1\n")
                .unwrap()
                .with_rewards("973:1:200:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 2 (Bow's class), 3 AP, range 1 to 6, 4 of neutral damage, and the
        // monster's own spell (type 0, attack) that does 1 of damage, so the low-level character is not brought to 0
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n8:1:3:1:6:0:100,1,1\n")
            .unwrap()
            .with_types("7:0\n8:0\n")
            .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 172), Some(329));

        // start the fight and take a place in it
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");

        // the monster is next to the character; the first class cast takes 4 of its real 6 life, so it survives
        let monster_cell = grid.neighbor(mine, 1, true);
        let life_before = realm.characters.named("Bow").expect("Bow").life.unwrap_or(i64::MAX);
        {
            let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
            let target = fight.fighters.iter_mut().find(|f| f.template == Some(973)).expect("the monster");
            target.cell = monster_cell;
        }
        let first = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 4-damage class spell leaves the 6-life monster alive: {first:?}"
        );
        let life = realm
            .fights
            .get(bow.fight.expect("the fight goes on"))
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| f.life)
            .expect("the monster");
        assert_eq!(life, 2, "the class spell took 4 of the monster's 6 life: {first:?}");

        // the turn passes and the monster plays on its own (ia 1): it takes its turn, then the turn comes back to the
        // character, which is still unharmed because the monster's low spell does no harm here
        let passed = realm.handle(&mut bow, "Gt").messages;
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
        let won = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the second class spell wins the fight: {won:?}"
        );
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 973 alone marks the objective: {won:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");
        assert!(bow.fight.is_none(), "the fight is over");

        // talking to 843 completes the quest and pays the 105 XP
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Bow").expect("Bow").xp.unwrap_or(0);
        let paid = realm.handle(&mut bow, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_173_to_the_end() {
        let (mut realm, grid, from) = walking();
        let here = realm.start.0;
        let other = 10307;
        // a cell to leave by and a walkable pair on the far map, so the character can land and walk on
        let (_, away, _) = neighbours(&grid, from).into_iter().find(|n| n.2).expect("a cell to leave by");
        let (land, hop) = landing(&grid, away);
        let mut index = MapIndex::with(&[(here, "synthetic", "ab"), (other, "other", "cd")]);
        index.set_grid(here, grid.clone());
        index.set_grid(other, grid.clone());
        let exits = crate::maps::parse_exits(&format!(
            "{here}:{away}>{other}:{land}\n{other}:{hop}>{here}:{land}\n{here}:{hop}>{other}:{land}\n"
        ))
        .unwrap();
        realm.maps = index.with_exits(exits).unwrap();
        realm.characters = Characters::parse("conta:Bow:2:0:1:-1:-1:-1\n").unwrap();
        // NPC 846 starts quest 173; the accept answer begins it, the other advances the finished step
        realm.npcs = crate::npcs::Npcs::parse(&format!("{here}:250:2:846:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.dialogs = Dialogs::parse("N846:3567\nQ3567::9101;9102\nR9101:M173\nR9102:A173\n").unwrap();
        realm.items = ItemTable::parse("384:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);

        // the accept answer starts quest 173 on its first step
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3567|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("173".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+173;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS173")), "QS173;0;0|332|1731,0||346|3567");

        // talking again with 846 takes the three items, marks the objective and pays 120 XP + 150 kamas
        realm.inventories.give("Bow", 384, 3, "");
        let delivered = realm.handle(&mut bow, "DC-1").messages;
        assert!(
            delivered.contains(&ServerMessage::Info { code: "022".into(), params: Some("3~384".into()) }),
            "{delivered:?}"
        );
        assert!(
            delivered.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "{delivered:?}"
        );
        assert!(
            delivered.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "08")),
            "{delivered:?}"
        );
        assert!(
            delivered.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "045")),
            "{delivered:?}"
        );
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 0, "the bag is emptied");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+173;0;;0;0", "a step with a neighbour stays open");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS173")), "QS173;0;0|346|1732,0|332|", "the step advances at once");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!((hero.xp, hero.level, hero.kamas), (Some(120), 2, 150));

        // the other answer finds the step already moved on (discover 10307)
        assert_eq!(realm.handle(&mut bow, "DR3567|9102").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QS173")), "QS173;0;0|346|1732,0|332|");

        // arriving on 10307 marks the discover objective, finishes the quest and pays 25 XP
        let arrived = finish_walk(&mut realm, &mut bow, &grid, from, away);
        assert_eq!(
            arrived.messages[0],
            ServerMessage::MapData { map: MapId(other), data: MapDate("other".into()), key: MapKey("cd".into()) },
            "{arrived:?}"
        );
        assert!(
            arrived.messages.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "{arrived:?}"
        );
        assert!(
            arrived.messages.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "056")),
            "{arrived:?}"
        );
        assert!(
            arrived.messages.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "08")),
            "{arrived:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+173;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS173")), "QS173;0;0|346|1732,1|332|");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!((hero.xp, hero.level, hero.kamas), (Some(145), 2, 150), "the 25 XP of the last step is added");
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_174_to_the_end() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // a walkable cell for the fixed group, so the character can land on it and fight
        let cell = (0..grid.count() as i32).find(|c| *c != from && grid.walkable(*c, false)).expect("a walkable cell");
        // one fixed group with the four monsters of quest 174, each alone (spec 31 §3, §14)
        let table = crate::monsters::Table::parse(
            "976:1:7001:100:a1120a:-1:501c1c:3\n974:1:7002:120:ffffff:-1:-1:4\n971:1:7003:120:ffffff:-1:-1:4\n980:1:7004:120:ffffff:-1:-1:4\n",
            &format!("{map}:0:0:0:0::{}@976,1|974,1|971,1|980,1\n", cell),
        )
        .unwrap()
        .with_sheets(
            "976:1:3:50:6:3:10:0,0,0,0,0,0,0:\n974:1:4:60:6:3:5:0,0,0,0,0,0,0:\n971:1:4:60:6:3:5:0,0,0,0,0,0,0:\n980:1:4:60:6:3:5:0,0,0,0,0,0,0:\n",
        )
        .unwrap()
        .with_rewards("976:1:200:50:70\n974:1:300:10:10\n971:1:300:10:10\n980:1:300:10:10\n")
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.items = ItemTable::parse("8536:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        // start 174 on its first step (the accept answer is covered by the seeded-start test)
        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 174), Some(333));
        assert_eq!(wrote(&realm.handle(&mut bow, "QS174")), "QS174;0;0|333|1741,0;1742,0;1743,0;1744,0|||3573");

        // win the fight alone against the group of 976, 974, 971 and 980
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");
        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
        for fighter in fight.fighters.iter_mut().filter(|f| f.team == 1) {
            fighter.life = 0;
        }
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(976)).expect("the monster");
        target.cell = monster_cell;
        target.life = 10;
        let won = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("174".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("174".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("370".into()) }).is_some(), "{won:?}");
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))),
            "the reward item enters the bag: {won:?}"
        );
        assert!(bow.fight.is_none(), "the fight is over");

        // all four objectives are done, the quest is finished and the reward is paid
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+174;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS174")), "QS174;0;0|333|1741,1;1742,1;1743,1;1744,1|||3573");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert!(hero.xp >= Some(370), "the 370 XP of the reward is added on top of the fight: {:?}", hero.xp);
        assert!(hero.level >= 2, "the character is at least level 2: {}", hero.level);
        let bag: Vec<(u32, u32)> = realm.inventories.of("Bow").iter().map(|i| (i.model, i.quantity)).collect();
        assert_eq!(bag, vec![(8536, 1)], "the reward item 8536 is in the bag");
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_179_to_the_end() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        // four NPCs on the start map, in file order: 860 (-1), 861 (-2), 862 (-3) and 855 (-4) (spec 31 §3, §14)
        realm.npcs = Npcs::parse(
            "1001:250:2:860:7101:100:1:-1:-1:-1:,,,,:-1\n\
             1001:251:2:861:7102:100:1:-1:-1:-1:,,,,:-1\n\
             1001:252:2:862:7103:100:1:-1:-1:-1:,,,,:-1\n\
             1001:253:2:855:7104:100:1:-1:-1:-1:,,,,:-1\n",
        )
        .unwrap();
        // 855 starts the quest (question 3636, answer 3208); the three guards answer with a speech and no answers
        realm.dialogs = Dialogs::parse(
            "N860:9001\nN861:9002\nN862:9003\nN855:3636\n\
             Q9001::\nQ9002::\nQ9003::\nQ3636::3208\nR3208:M179\n",
        )
        .unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);

        // the accept answer at 855 starts quest 179 on its first step
        realm.handle(&mut bow, "DC-4");
        assert_eq!(
            realm.handle(&mut bow, "DR3636|3208").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("179".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+179;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS179")), "QS179;0;0|345|1791,0;1792,0;1793,0;1794,0|||3636");

        // each guard marks its talk objective; the dialog has no answer, so the player leaves it (DV)
        let ask = |question| ServerMessage::DialogQuestion { question, params: vec![], answers: vec![] };
        let notice = ServerMessage::Info { code: "055".into(), params: Some("179".into()) };
        assert_eq!(
            realm.handle(&mut bow, "DC-1").messages,
            vec![ServerMessage::DialogStarted(-1), ask(9001), notice.clone()]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS179")), "QS179;0;0|345|1791,1;1792,0;1793,0;1794,0|||3636");
        realm.handle(&mut bow, "DV");

        assert_eq!(
            realm.handle(&mut bow, "DC-2").messages,
            vec![ServerMessage::DialogStarted(-2), ask(9002), notice.clone()]
        );
        realm.handle(&mut bow, "DV");

        assert_eq!(realm.handle(&mut bow, "DC-3").messages, vec![ServerMessage::DialogStarted(-3), ask(9003), notice]);
        realm.handle(&mut bow, "DV");

        // back to 855: the last talk objective completes the step, finishes the quest and pays 230 XP
        let paid = realm.handle(&mut bow, "DC-4").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("179".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("179".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("230".into()) }).is_some(), "{paid:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+179;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS179")), "QS179;0;0|345|1791,1;1792,1;1793,1;1794,1|||3636");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!((hero.xp, hero.level), (Some(230), 2), "the 230 XP of the reward is added");
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_180_to_the_end() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        // four NPCs on the start map, in file order: 858 (-1), 859 (-2), 848 (-3) and 855 (-4) (spec 31 §3, §16)
        realm.npcs = Npcs::parse(
            "1001:250:2:858:7101:100:1:-1:-1:-1:,,,,:-1\n\
             1001:251:2:859:7102:100:1:-1:-1:-1:,,,,:-1\n\
             1001:252:2:848:7103:100:1:-1:-1:-1:,,,,:-1\n\
             1001:253:2:855:7104:100:1:-1:-1:-1:,,,,:-1\n",
        )
        .unwrap();
        // 855 starts the quest (question 3637, answer 3209); the three others answer with a speech and no answers
        realm.dialogs = Dialogs::parse(
            "N858:9001\nN859:9002\nN848:9003\nN855:3637\n\
             Q9001::\nQ9002::\nQ9003::\nQ3637::3209\nR3209:M180\n",
        )
        .unwrap();
        realm.items = ItemTable::parse("8535:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);
        let bow_id = realm.characters.named("Bow").expect("Bow").id;

        // 180 requires 179 finished: the accept answer at 855 does nothing while 179 is still open
        realm.handle(&mut bow, "DC-4");
        assert_eq!(
            realm.handle(&mut bow, "DR3637|3209").messages,
            vec![ServerMessage::DialogEnded],
            "the required quest is not finished"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+", "no quest started");
        assert!(realm.handle(&mut bow, "QS180").messages.is_empty());

        // 179 is now finished, so the accept answer at 855 starts quest 180 on its first step
        realm.quest_books.set(
            bow_id,
            179,
            QuestProgress { step: 179, done: BTreeSet::from([1791, 1792, 1793, 1794]), finished: true },
        );
        realm.handle(&mut bow, "DC-4");
        assert_eq!(
            realm.handle(&mut bow, "DR3637|3209").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("180".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+179;1;;0;0|180;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS180")), "QS180;0;0|347|1801,0;1802,0;1803,0;1804,0|||3637");

        // each of 858, 859 and 848 marks its talk objective; the dialog has no answer, so the player leaves it (DV)
        let ask = |question| ServerMessage::DialogQuestion { question, params: vec![], answers: vec![] };
        let notice = ServerMessage::Info { code: "055".into(), params: Some("180".into()) };
        assert_eq!(
            realm.handle(&mut bow, "DC-1").messages,
            vec![ServerMessage::DialogStarted(-1), ask(9001), notice.clone()]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QS180")), "QS180;0;0|347|1801,1;1802,0;1803,0;1804,0|||3637");
        realm.handle(&mut bow, "DV");

        assert_eq!(
            realm.handle(&mut bow, "DC-2").messages,
            vec![ServerMessage::DialogStarted(-2), ask(9002), notice.clone()]
        );
        realm.handle(&mut bow, "DV");

        assert_eq!(realm.handle(&mut bow, "DC-3").messages, vec![ServerMessage::DialogStarted(-3), ask(9003), notice]);
        realm.handle(&mut bow, "DV");

        // back to 855: the last talk objective completes the step, finishes the quest and pays 150 XP + item 8535
        let paid = realm.handle(&mut bow, "DC-4").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("180".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("180".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("150".into()) }).is_some(), "{paid:?}");
        assert!(
            paid.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))),
            "the reward item enters the bag: {paid:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+179;1;;0;0|180;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS180")), "QS180;0;0|347|1801,1;1802,1;1803,1;1804,1|||3637");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!((hero.xp, hero.level), (Some(150), 2), "the 150 XP of the reward is added");
        let bag: Vec<(u32, u32)> = realm.inventories.of("Bow").iter().map(|i| (i.model, i.quantity)).collect();
        assert_eq!(bag, vec![(8535, 1)], "the reward item 8535 is in the bag");
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_181_to_the_end() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        // three NPCs on the start map, in file order: 856 (-1), 857 (-2) and 858 (-3) (spec 31 §3, §17)
        realm.npcs = Npcs::parse(
            "1001:250:2:856:7101:100:1:-1:-1:-1:,,,,:-1\n\
             1001:251:2:857:7102:100:1:-1:-1:-1:,,,,:-1\n\
             1001:252:2:858:7103:100:1:-1:-1:-1:,,,,:-1\n",
        )
        .unwrap();
        // 856 starts the quest (question 3646, answer 9101); 857 and 858 answer with a speech and no answers
        realm.dialogs = Dialogs::parse(
            "N856:3646\nN857:3655\nN858:3656\n\
             Q3646::9101\nQ3655::\nQ3656::\nR9101:M181\n",
        )
        .unwrap();
        realm.items = ItemTable::parse("8528:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);

        // the accept answer at 856 starts quest 181 on its first step
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3646|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("181".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+181;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS181")), "QS181;0;0|343|745,0||342|3646");

        // talking to 857 marks the talk objective; the dialog has no answer, so the player leaves it (DV)
        let ask = |question| ServerMessage::DialogQuestion { question, params: vec![], answers: vec![] };
        // the first step pays its 50 XP there and the quest moves on to the delivery step
        let talked = realm.handle(&mut bow, "DC-2").messages;
        assert_eq!(
            talked[..3],
            [
                ServerMessage::DialogStarted(-2),
                ask(3655),
                ServerMessage::Info { code: "055".into(), params: Some("181".into()) },
            ]
        );
        assert!(talked.contains(&ServerMessage::Info { code: "08".into(), params: Some("50".into()) }), "{talked:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS181")), "QS181;0;0|342|744,0|343||3659");
        // the last objective of the step moves it on at once, so the delivery step is already open
        realm.handle(&mut bow, "DV");

        // talking to 858 with the recipe in the bag takes it, completes the step, finishes the quest and pays 50 XP + 75 kamas
        realm.inventories.give("Bow", 8528, 1, "");
        let paid = realm.handle(&mut bow, "DC-3").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("1~8528".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("181".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("181".into()) }).is_some(), "{paid:?}");
        assert!(
            at(&ServerMessage::Info { code: "08".into(), params: Some("50".into()) }).is_none(),
            "the 50 XP was paid at 857: {paid:?}"
        );
        assert!(at(&ServerMessage::Info { code: "045".into(), params: Some("75".into()) }).is_some(), "{paid:?}");
        realm.handle(&mut bow, "DV");
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 0, "the bag is emptied");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+181;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS181")), "QS181;0;0|342|744,1|343||3659");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(
            (hero.xp, hero.level, hero.kamas),
            (Some(50), 1, 75),
            "the 50 XP and 75 kamas of the reward are added"
        );
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_182_to_the_end() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        // one NPC on the start map, in file order: 859 (-1) (spec 31 §3, §19)
        realm.npcs = Npcs::parse("1001:250:2:859:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        // 859 receives the item and answers with a speech and no answers
        realm.dialogs = Dialogs::parse("N859:3666\nQ3666::\n").unwrap();
        realm.items = ItemTable::parse("8529:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);
        let bow_id = realm.characters.named("Bow").expect("Bow").id;

        // 182 requires 181 finished: it does not start while 181 is still open
        assert_eq!(realm.quest_books.begin(bow_id, 182), None, "the required quest is not finished");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+");
        assert!(realm.handle(&mut bow, "QS182").messages.is_empty());

        // 181 is now finished, so 182 starts on its first step
        realm.quest_books.set(bow_id, 181, QuestProgress { step: 342, done: BTreeSet::from([744]), finished: true });
        assert_eq!(realm.quest_books.begin(bow_id, 182), Some(344));
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+181;1;;0;0|182;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS182")), "QS182;0;0|344|746,0|||3666");

        // talking to 859 with the item in the bag takes it, completes the step, finishes the quest and pays 150 XP
        realm.inventories.give("Bow", 8529, 1, "");
        let paid = realm.handle(&mut bow, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("1~8529".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("182".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("182".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("150".into()) }).is_some(), "{paid:?}");
        realm.handle(&mut bow, "DV");
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 0, "the bag is emptied");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+181;1;;0;0|182;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS182")), "QS182;0;0|344|746,1|||3666");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!((hero.xp, hero.level), (Some(150), 2), "the 150 XP of the reward is added");
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_181_then_182_in_sequence() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        // four NPCs on the start map, in file order: 856 (-1), 857 (-2), 858 (-3) and 859 (-4) (spec 31 §3, §17, §19)
        realm.npcs = Npcs::parse(
            "1001:250:2:856:7101:100:1:-1:-1:-1:,,,,:-1\n\
             1001:251:2:857:7102:100:1:-1:-1:-1:,,,,:-1\n\
             1001:252:2:858:7103:100:1:-1:-1:-1:,,,,:-1\n\
             1001:253:2:859:7104:100:1:-1:-1:-1:,,,,:-1\n",
        )
        .unwrap();
        // 856 starts 181 (question 3646, answer 9101); 857, 858 and 859 answer with a speech and no answers
        realm.dialogs = Dialogs::parse(
            "N856:3646\nN857:3655\nN858:3656\nN859:3666\n\
             Q3646::9101\nQ3655::\nQ3656::\nQ3666::\nR9101:M181\n",
        )
        .unwrap();
        realm.items = ItemTable::parse("8528:10:1:1:0::\n8529:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);
        let bow_id = realm.characters.named("Bow").expect("Bow").id;

        // 182 requires 181 finished: it does not start while 181 is still open
        assert_eq!(realm.quest_books.begin(bow_id, 182), None, "the required quest is not finished");

        // the accept answer at 856 starts quest 181 on its first step
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3646|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("181".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+181;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS181")), "QS181;0;0|343|745,0||342|3646");

        // talking to 857 marks the talk objective; the dialog has no answer, so the player leaves it (DV)
        let ask = |question| ServerMessage::DialogQuestion { question, params: vec![], answers: vec![] };
        // the first step pays its 50 XP there and the quest moves on to the delivery step
        let talked = realm.handle(&mut bow, "DC-2").messages;
        assert_eq!(
            talked[..3],
            [
                ServerMessage::DialogStarted(-2),
                ask(3655),
                ServerMessage::Info { code: "055".into(), params: Some("181".into()) },
            ]
        );
        assert!(talked.contains(&ServerMessage::Info { code: "08".into(), params: Some("50".into()) }), "{talked:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS181")), "QS181;0;0|342|744,0|343||3659");
        // the last objective of the step moves it on at once, so the delivery step is already open
        realm.handle(&mut bow, "DV");

        // talking to 858 with the recipe in the bag finishes 181 through real play and pays 50 XP + 75 kamas
        realm.inventories.give("Bow", 8528, 1, "");
        let paid = realm.handle(&mut bow, "DC-3").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("1~8528".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("181".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("181".into()) }).is_some(), "{paid:?}");
        assert!(
            at(&ServerMessage::Info { code: "08".into(), params: Some("50".into()) }).is_none(),
            "the 50 XP was paid at 857: {paid:?}"
        );
        assert!(at(&ServerMessage::Info { code: "045".into(), params: Some("75".into()) }).is_some(), "{paid:?}");
        realm.handle(&mut bow, "DV");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+181;1;;0;0");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!((hero.xp, hero.level, hero.kamas), (Some(50), 1, 75), "the 181 reward is paid");

        // 181 is now finished, so 182 starts on its first step (the chain unlocks by play, not by a set)
        assert_eq!(realm.quest_books.begin(bow_id, 182), Some(344));
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+181;1;;0;0|182;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS182")), "QS182;0;0|344|746,0|||3666");

        // talking to 859 with the item in the bag finishes 182 and pays 150 XP
        realm.inventories.give("Bow", 8529, 1, "");
        let paid = realm.handle(&mut bow, "DC-4").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("1~8529".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("182".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("182".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("150".into()) }).is_some(), "{paid:?}");
        realm.handle(&mut bow, "DV");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+181;1;;0;0|182;1;;0;0");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!((hero.xp, hero.level), (Some(200), 2), "the 182 reward is added on top of the 181 one");
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_183_to_the_end() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        // one NPC on the start map, in file order: 868 (-1) (spec 31 §3, §18)
        realm.npcs = Npcs::parse("1001:250:2:868:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        // 868 starts the quest (question 3706, answer 3248) and answers with a speech and no answers afterwards
        realm.dialogs =
            Dialogs::parse("N868:3706\nQ3706::3248\nQ3707::3250;3249\nR3248:X\nR3249:X\nR3250:X\n").unwrap();
        realm.dialogs.scripts = crate::scripts::Scripts::parse(
            "868|avail:183|0|ask:3706:3248\n868|avail:183|3248|quest:183;ask:3707:3250,3249\n\
             868|open:183|0|ask:3707:3250,3249\n868|open:183|3250|xp:5;obj:183:1831;end\n",
        )
        .unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);

        // the accept answer at 868 starts quest 183 on its first step
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3706|3248").messages,
            vec![
                ServerMessage::Info { code: "054".into(), params: Some("183".into()) },
                ServerMessage::DialogQuestion { question: 3707, params: vec![], answers: vec![3250, 3249] }
            ]
        );
        realm.handle(&mut bow, "DV");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+183;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS183")), "QS183;0;0|348|1831,0|||3706");

        // talking to 868 again marks the talk objective, completes the step, finishes the quest and pays 20 XP
        realm.handle(&mut bow, "DC-1");
        let paid = realm.handle(&mut bow, "DR3707|3250").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("183".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("183".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("20".into()) }).is_some(), "{paid:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+183;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS183")), "QS183;0;0|348|1831,1|||3706");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!((hero.xp, hero.level), (Some(25), 1), "the 5 XP of the script and the 20 of the reward are added");
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_184_to_the_end() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        // one NPC on the start map, in file order: 869 (-1) (spec 31 §3, §19)
        realm.npcs = Npcs::parse("1001:250:2:869:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        // 869 starts the quest (question 3710, answer 9101) and answers with a speech and no answers afterwards
        realm.dialogs = Dialogs::parse("N869:3710\nQ3710::9101\nR9101:M184\n").unwrap();
        // the two bring items and the two reward items the table needs to hand back
        realm.items = ItemTable::parse("289:10:1:1:0::\n421:10:1:1:0::\n6897:10:1:1:0::\n8537:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);

        // the accept answer at 869 starts quest 184 on its first step
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3710|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("184".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+184;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS184")), "QS184;0;0|349|1841,0;1842,0|||3710");

        // talking to 869 with both items in the bag takes them, completes the step, finishes the quest and pays
        // 250 XP + 2 of 6897 + 1 of 8537
        realm.inventories.give("Bow", 289, 6, "");
        realm.inventories.give("Bow", 421, 6, "");
        let paid = realm.handle(&mut bow, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("6~289".into()) }), "{paid:?}");
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("6~421".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("184".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("184".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("250".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "021".into(), params: Some("2~6897".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "021".into(), params: Some("1~8537".into()) }).is_some(), "{paid:?}");
        realm.handle(&mut bow, "DV");
        let mut bag: Vec<(u32, u32)> = realm.inventories.of("Bow").iter().map(|i| (i.model, i.quantity)).collect();
        bag.sort();
        assert_eq!(bag, vec![(6897, 2), (8537, 1)], "the bring items are gone and the reward items are in the bag");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+184;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS184")), "QS184;0;0|349|1841,1;1842,1|||3710");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!((hero.xp, hero.level), (Some(250), 2), "the 250 XP of the reward is added");
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_185_to_the_end() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        // one NPC on the start map, in file order: 870 (-1) (spec 31 §3, §19)
        realm.npcs = Npcs::parse("1001:250:2:870:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        // 870 starts the quest (question 3718, answer 3258) and answers with a speech and no answers afterwards
        realm.dialogs = Dialogs::parse("N870:3718\nQ3718::3258\nR3258:M185\n").unwrap();
        // the bring item the table needs to take
        realm.items = ItemTable::parse("311:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);

        // the accept answer at 870 starts quest 185 on its first step
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3718|3258").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("185".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+185;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS185")), "QS185;0;0|350|1851,0|||3718");

        // talking to 870 with four items in the bag takes them, completes the step, finishes the quest and pays
        // 75 XP + 25 kamas
        realm.inventories.give("Bow", 311, 4, "");
        let paid = realm.handle(&mut bow, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("4~311".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("185".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("185".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("75".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "045".into(), params: Some("25".into()) }).is_some(), "{paid:?}");
        realm.handle(&mut bow, "DV");
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 0, "the bag is emptied");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+185;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS185")), "QS185;0;0|350|1851,1|||3718");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(
            (hero.xp, hero.level, hero.kamas),
            (Some(75), 1, 25),
            "the 75 XP and 25 kamas of the reward are added"
        );
    }

    #[test]
    fn an_npc_script_drives_quest_185_through_its_four_states() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        realm.npcs = Npcs::parse("1001:250:2:870:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        // the script of 870 (spec 46 §27); the question table has nothing for it
        realm.dialogs.scripts = crate::scripts::Scripts::parse(
            "870|avail:185|0|ask:3718:3258,3257\n870|avail:185|3257|end\n870|avail:185|3258|quest:185;end\n\
                 870|open:185|-|bring:185;ask:3719:3259;else;ask:3720\n870|-|3259|end\n870|done:185|-|ask:3721\n",
        )
        .unwrap();
        realm.items = ItemTable::parse("311:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);
        let question =
            |n: u32, answers: Vec<u32>| ServerMessage::DialogQuestion { question: n, params: vec![], answers };

        // available: the offer, with its two answers; declining ends the dialog and starts nothing
        let opened = realm.handle(&mut bow, "DC-1").messages;
        assert_eq!(opened, vec![ServerMessage::DialogStarted(-1), question(3718, vec![3258, 3257])]);
        assert_eq!(realm.handle(&mut bow, "DR3718|3257").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+");
        // an answer the question does not offer ends the dialog
        realm.handle(&mut bow, "DC-1");
        assert_eq!(realm.handle(&mut bow, "DR3718|1").messages, vec![ServerMessage::DialogEnded]);

        // accepting starts 185
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3718|3258").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("185".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+185;0;;0;0");

        // in progress without the items: the failure question, which offers nothing
        let waiting = realm.handle(&mut bow, "DC-1").messages;
        assert_eq!(waiting, vec![ServerMessage::DialogStarted(-1), question(3720, vec![])]);
        realm.handle(&mut bow, "DV");

        // in progress with the items: they are taken, the quest finishes, the thanks question offers 3259
        realm.inventories.give("Bow", 311, 4, "");
        let paid = realm.handle(&mut bow, "DC-1").messages;
        assert!(paid.contains(&question(3719, vec![3259])), "{paid:?}");
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("4~311".into()) }), "{paid:?}");
        assert!(paid.contains(&ServerMessage::Info { code: "056".into(), params: Some("185".into()) }), "{paid:?}");
        assert_eq!(realm.handle(&mut bow, "DR3719|3259").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+185;1;;0;0");

        // finished: the last rule
        let after = realm.handle(&mut bow, "DC-1").messages;
        assert_eq!(after, vec![ServerMessage::DialogStarted(-1), question(3721, vec![])]);
    }

    /// The wanted board of the guard 606 (spec 41 §26): for each of the eleven quests, the rule written here starts it on
    /// its answer; once the quest is open the pack rules of the board offer the answer of the trophy in the bag, take the
    /// trophy on it, complete the objective, pay the step and finish the quest, and show the final question 2906.
    #[test]
    fn the_wanted_board_of_606_starts_takes_the_trophy_and_pays_each_of_the_eleven_quests() {
        // quest, answer, trophy, kamas
        let board = [
            (34, 2113, 6875, 200),
            (30, 2109, 6871, 2000),
            (115, 2550, 7351, 6000),
            (33, 2112, 6874, 33600),
            (32, 2111, 6873, 19200),
            (119, 2554, 7350, 16000),
            (35, 2114, 6876, 32000),
            (117, 2552, 7353, 25000),
            (116, 2551, 7352, 64000),
            (29, 2108, 6870, 72500),
            (118, 2553, 7354, 112500),
        ];
        assert_eq!(crate::quests::wanted().len(), board.len());
        let info = |code: &str, params: &str| ServerMessage::Info { code: code.into(), params: Some(params.into()) };
        for (quest, answer, trophy, kamas) in board {
            let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
            realm.npcs = Npcs::parse("1001:250:2:606:1211:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
            let objective = crate::quests::wanted()
                .into_iter()
                .find(|q| q.id == quest)
                .and_then(|q| q.steps.first().and_then(|s| s.objectives.first().map(|o| o.id)))
                .expect("the objective of the wanted quest");
            // the first two rules are the stand-in start; the last two are the pack rules of the board (`roteiros-npc.txt`)
            realm.dialogs.scripts = crate::scripts::Scripts::parse(&format!(
                "606|avail:{quest}|0|ask:2450:{answer}\n606|avail:{quest}|{answer}|quest:{quest};end\n\
                 606|-|0|ask:2450:{answer}={trophy}:held\n\
                 606|-|{answer}|take:{trophy}:1;obj:{quest}:{objective};ask:2906;else;end\n"
            ))
            .unwrap();
            realm.items = ItemTable::parse(&format!("{trophy}:32:1:0:1::\n")).unwrap();
            for wanted in crate::quests::wanted() {
                realm.quest_books.table_mut().insert(wanted).expect("quest");
            }
            let mut bow = enter(&mut realm);
            let hero = bow.selected.expect("chosen");
            realm.inventories.give("Bow", trophy, 1, "");

            // the board starts the quest on its answer, with the trophy in the bag and nothing taken
            realm.handle(&mut bow, "DC-1");
            let started = realm.handle(&mut bow, &format!("DR2450|{answer}")).messages;
            assert_eq!(started, vec![info("054", &quest.to_string()), ServerMessage::DialogEnded], "quest {quest}");
            assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 1);

            // the same answer once the quest is open takes the trophy, pays the kamas and finishes the quest
            realm.handle(&mut bow, "DC-1");
            let paid = realm.handle(&mut bow, &format!("DR2450|{answer}")).messages;
            for notice in
                [info("022", &format!("1~{trophy}")), info("055", &quest.to_string()), info("056", &quest.to_string())]
            {
                assert!(paid.contains(&notice), "quest {quest}: {notice:?} in {paid:?}");
            }
            assert!(paid.contains(&info("045", &kamas.to_string())), "quest {quest}: {paid:?}");
            assert!(!paid.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "08")), "no XP");
            assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 0, "trophy taken");
            assert_eq!(wrote(&realm.handle(&mut bow, "QL")), format!("QL+{quest};1;;0;0"));
            assert_eq!(realm.characters.get(hero).expect("hero").kamas, kamas, "quest {quest}");
        }
    }

    /// The pack rules of the board (spec 46 §27, `held`): the question lists the answer of each trophy the bag holds, in
    /// the order of the rule; an answer takes its trophy even when the quest was never started (nothing is paid, as in
    /// the reference) and shows 2906; with no trophy the answer takes nothing and the dialog ends.
    #[test]
    fn the_board_of_606_offers_one_answer_for_each_trophy_in_the_bag() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        realm.npcs = Npcs::parse("1001:250:2:606:1211:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs.scripts = crate::scripts::Scripts::parse(
            "606|-|0|ask:2450:2113=6875,2109=6871:held\n606|-|2113|take:6875:1;obj:34:207;ask:2906;else;end\n\
             606|-|2109|take:6871:1;obj:30:213;ask:2906;else;end\n",
        )
        .unwrap();
        realm.items = ItemTable::parse("6875:32:1:0:1::\n6871:32:1:0:1::\n").unwrap();
        for wanted in crate::quests::wanted() {
            realm.quest_books.table_mut().insert(wanted).expect("quest");
        }
        let mut bow = enter(&mut realm);
        let question =
            |n: u32, answers: Vec<u32>| ServerMessage::DialogQuestion { question: n, params: vec![], answers };
        let ask = |realm: &mut Realm, bow: &mut Session| realm.handle(bow, "DC-1").messages;

        assert_eq!(ask(&mut realm, &mut bow), vec![ServerMessage::DialogStarted(-1), question(2450, vec![])]);
        realm.handle(&mut bow, "DV");
        realm.inventories.give("Bow", 6871, 1, "");
        assert_eq!(ask(&mut realm, &mut bow), vec![ServerMessage::DialogStarted(-1), question(2450, vec![2109])]);
        realm.handle(&mut bow, "DV");
        realm.inventories.give("Bow", 6875, 1, "");
        assert_eq!(ask(&mut realm, &mut bow), vec![ServerMessage::DialogStarted(-1), question(2450, vec![2113, 2109])]);

        // the quest 34 was never started: its trophy is taken, nothing is paid and the final question comes
        let taken = realm.handle(&mut bow, "DR2450|2113").messages;
        assert!(taken.contains(&question(2906, vec![])), "{taken:?}");
        assert!(!taken.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055" || code == "056")));
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.model).collect::<Vec<_>>(), vec![6871]);
        realm.handle(&mut bow, "DV");
        assert_eq!(ask(&mut realm, &mut bow), vec![ServerMessage::DialogStarted(-1), question(2450, vec![2109])]);
    }

    /// Minimum level (spec 41 §26): below it the answer of the board and the `avail` rule start nothing and say nothing;
    /// at the level the quest starts.
    #[test]
    fn a_quest_below_its_minimum_level_does_not_start_and_says_nothing() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        realm.npcs = Npcs::parse("1001:250:2:606:1211:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs.scripts =
            crate::scripts::Scripts::parse("606|-|0|ask:2450:2553\n606|avail:118|2553|quest:118;end\n606|-|2553|end\n")
                .unwrap();
        for wanted in crate::quests::wanted() {
            realm.quest_books.table_mut().insert(wanted).expect("quest");
        }
        realm.quest_books.set_min_levels(crate::quests::min_levels());
        let mut bow = enter(&mut realm);
        let hero = bow.selected.expect("chosen");
        realm.characters.get_mut(hero).expect("hero").level = 90;
        realm.handle(&mut bow, "DC-1");
        let refused = realm.handle(&mut bow, "DR2450|2553").messages;
        assert_eq!(refused, vec![ServerMessage::DialogEnded]);
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+");
        realm.characters.get_mut(hero).expect("hero").level = 91;
        realm.handle(&mut bow, "DC-1");
        let started = realm.handle(&mut bow, "DR2450|2553").messages;
        assert_eq!(
            started,
            vec![ServerMessage::Info { code: "054".into(), params: Some("118".into()) }, ServerMessage::DialogEnded]
        );
    }

    #[test]
    fn an_npc_script_completes_objectives_takes_items_and_gives_experience() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        realm.npcs = Npcs::parse("1001:250:2:900:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs.scripts = crate::scripts::Scripts::parse(
            "900|avail:900|0|ask:3600:3601\n900|avail:900|3601|quest:900;end\n\
             900|open:900+todo:900:9001|0|obj:900:9001;ask:3683\n\
             900|open:900+has:900:9001+!has:900:9002|0|take:311:2;obj:900:9002;ask:3684;else;ask:3685\n\
             900|step:900:12+breed:2|0|xp:5;obj:900:9003;end\n900|step:900:12|0|end\n\
             900|done:900+!breed:2|0|ask:3686\n900|done:900|0|ask:3687\n",
        )
        .unwrap();
        realm.items = ItemTable::parse("311:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        let step = |id, previous, next, objectives: Vec<u32>, xp| Step {
            id,
            objectives: objectives.into_iter().map(|id| Objective { id, kind: ObjectiveKind::Later }).collect(),
            previous,
            next,
            question: None,
            reward: Reward { xp, kamas: 0, items: vec![] },
        };
        let quest = Quest {
            id: 900,
            account: false,
            repeatable: false,
            order: None,
            requires: None,
            steps: vec![step(11, None, Some(12), vec![9001, 9002], 10), step(12, Some(11), None, vec![9003], 0)],
        };
        realm.quest_books.table_mut().insert(quest).expect("quest");
        let mut bow = enter(&mut realm);
        let hero = bow.selected.expect("chosen");
        let question =
            |n: u32, answers: Vec<u32>| ServerMessage::DialogQuestion { question: n, params: vec![], answers };
        let info = |code: &str, params: &str| ServerMessage::Info { code: code.into(), params: Some(params.into()) };

        realm.handle(&mut bow, "DC-1");
        realm.handle(&mut bow, "DR3600|3601");
        assert_eq!(realm.quest_books.step_of(hero, 900), Some(11));

        // the objective is open: the step completes it, the notice follows the question
        let first = realm.handle(&mut bow, "DC-1").messages;
        assert_eq!(first, vec![ServerMessage::DialogStarted(-1), question(3683, vec![]), info("055", "900")]);
        assert!(realm.quest_books.objective_is(hero, 900, 9001, true));
        realm.handle(&mut bow, "DV");

        // without the two items the take fails and the else question is shown; nothing is completed
        let short = realm.handle(&mut bow, "DC-1").messages;
        assert_eq!(short, vec![ServerMessage::DialogStarted(-1), question(3685, vec![])]);
        assert!(!realm.quest_books.objective_is(hero, 900, 9002, true));
        realm.handle(&mut bow, "DV");

        // with them: taken, the objective is completed, the step reward is paid and the quest moves to step 12
        realm.inventories.give("Bow", 311, 2, "");
        let paid = realm.handle(&mut bow, "DC-1").messages;
        assert!(paid.contains(&info("022", "2~311")), "{paid:?}");
        assert!(paid.contains(&question(3684, vec![])), "{paid:?}");
        assert!(paid.contains(&info("08", "10")), "{paid:?}");
        assert_eq!(realm.quest_books.step_of(hero, 900), Some(12));
        realm.handle(&mut bow, "DV");

        // step 12 for a class 2: 5 XP at once, then the last objective finishes the quest and the dialog ends
        let last = realm.handle(&mut bow, "DC-1").messages;
        assert!(last.contains(&info("08", "5")), "{last:?}");
        assert!(last.contains(&info("056", "900")), "{last:?}");
        assert_eq!(last.last(), Some(&ServerMessage::DialogEnded), "{last:?}");
        assert_eq!(realm.quest_books.step_of(hero, 900), None);
        assert_eq!(realm.characters.named("Bow").map(|c| c.xp), Some(Some(15)));
        realm.handle(&mut bow, "DV");

        // finished: the class 2 rule (the negated breed rule does not hold)
        let after = realm.handle(&mut bow, "DC-1").messages;
        assert_eq!(after, vec![ServerMessage::DialogStarted(-1), question(3687, vec![])]);
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_188_to_the_end() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // a monster group that includes model 999, the monster of quest 188 (spec 31 §3, §18)
        let table = crate::monsters::Table::parse(
            "999:1:7001:100:a1120a:-1:501c1c:3\n9002:1:7002:120:ffffff:-1:-1:4\n",
            &format!("{map}:3:3:-1:8:999,1|9002,1\n"),
        )
        .unwrap()
        .with_sheets("999:1:3:50:6:3:10:0,0,0,0,0,0,0:\n9002:1:4:60:6:3:5:0,0,0,0,0,0,0:\n")
        .unwrap()
        .with_rewards("999:1:200:50:70\n9002:1:300:10:10\n")
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.dialogs = Dialogs::parse("N876:3771\nQ3771::9101\nR9101:M188\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        // start 188 on its first step (the accept answer is covered by the seeded-start test)
        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 188), Some(358));
        assert_eq!(wrote(&realm.handle(&mut bow, "QS188")), "QS188;0;0|358|778,0|||3771");

        // win the fight alone against model 999
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");
        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
        for fighter in fight.fighters.iter_mut().filter(|f| f.team == 1) {
            fighter.life = 0;
        }
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(999)).expect("the monster");
        target.cell = monster_cell;
        target.life = 10;
        let won = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 999 alone marks the objective: {won:?}"
        );
        assert!(bow.fight.is_none(), "the fight is over");

        // the fight was the last objective: the step is done, the quest is finished and the 25 XP are paid right away
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("188".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("188".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("25".into()) }).is_some(), "{won:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+188;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS188")), "QS188;0;0|358|778,1|||3771");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(hero.xp, Some(xp_after_fight(&won) + 25), "the 25 XP of the reward are added to the fight's");
        assert!(hero.level >= 2, "the character is at least level 2: {}", hero.level);
    }

    #[test]
    fn a_script_gives_an_item_once_points_the_compass_and_asks_with_the_name() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        realm.npcs = Npcs::parse("1001:250:2:900:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs.scripts = crate::scripts::Scripts::parse(
            "900|!item:8528|0|give:8528:2;compass:1:3;ask:3653\n900|-|0|ask:3766:3397:name\n900|-|3397|end\n",
        )
        .unwrap();
        realm.items = ItemTable::parse("8528:10:1:1:0::\n").unwrap();
        let mut bow = enter(&mut realm);
        let first = realm.handle(&mut bow, "DC-1").messages;
        assert!(first.contains(&ServerMessage::Compass(Some((1, 3)))), "{first:?}");
        assert!(
            first.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(items) if items[0].model == 8528)),
            "{first:?}"
        );
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 2);
        assert_eq!(
            first.last(),
            Some(&ServerMessage::DialogQuestion { question: 3653, params: vec![], answers: vec![] })
        );
        realm.handle(&mut bow, "DV");
        // holding the item, the next rule answers and the question carries the name of the character
        let again = realm.handle(&mut bow, "DC-1").messages;
        assert_eq!(
            again.last(),
            Some(&ServerMessage::DialogQuestion { question: 3766, params: vec!["Bow".into()], answers: vec![3397] })
        );
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 2, "nothing more is given");
    }

    #[test]
    fn a_script_fight_step_ends_the_dialog_starts_the_fight_and_a_win_marks_the_defeat_objective() {
        let (mut realm, _grid, _from, _group) = group_realm();
        let map = realm.start.0;
        let table =
            crate::monsters::Table::parse("999:1:7001:100:a1120a:-1:501c1c:3\n", &format!("{map}:0:0:-1:8:999,1\n"))
                .unwrap()
                .with_sheets("999:1:3:50:6:3:10:0,0,0,0,0,0,0:\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        realm.npcs = Npcs::parse(&format!("{map}:250:2:876:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.dialogs.scripts =
            crate::scripts::Scripts::parse("876|-|0|ask:3771:9101\n876|-|9101|fight:999:1\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");
        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 188), Some(358));
        realm.handle(&mut bow, "DC-1");
        let started = realm.handle(&mut bow, "DR3771|9101").messages;
        assert_eq!(started.first(), Some(&ServerMessage::DialogEnded), "{started:?}");
        let places = started
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the placement cells: {started:?}"));
        assert!(bow.fight.is_some());
        assert_eq!(realm.fights.get(bow.fight.unwrap()).map(|f| (f.group, f.scripted)), Some((None, true)));
        let mine = join_places(&places).into_iter().next().expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");
        // the monster falls (no fighter moves) and the fight ends by the clock path, as when the last one dies
        let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(999)).expect("the monster");
        target.life = 0;
        let _ = rx.try_iter().count();
        crate::session::combat::connected_ticks(1, &mut world_of(&mut realm));
        let won: Vec<ServerMessage> = rx.try_iter().collect();
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 999 alone marks the objective: {won:?}"
        );
        assert!(realm.fights.get(bow.fight.unwrap()).is_none(), "the fight is over");
        // the session still points at the gone fight until its next message, which sends it back to its map
        // (spec 41 §13): a normal out-of-fight action then works
        let after = realm.handle(&mut bow, "QL").messages;
        assert!(bow.fight.is_none(), "the next message clears the stale fight");
        assert!(after.iter().any(|m| m.write().starts_with("QL")), "{after:?}");
    }

    #[test]
    fn a_script_fight_step_of_three_monsters_stands_each_grade_on_the_foe_team() {
        let (mut realm, _grid, _from, _group) = group_realm();
        let map = realm.start.0;
        let table = crate::monsters::Table::parse(
            "999:1:7001:100:a1120a:-1:501c1c:3\n999:2:7001:100:a1120a:-1:501c1c:3\n999:3:7001:100:a1120a:-1:501c1c:3\n",
            &format!("{map}:0:0:-1:8:999,1\n"),
        )
        .unwrap()
        .with_sheets(
            "999:1:3:50:6:3:10:0,0,0,0,0,0,0:\n999:2:4:60:6:3:10:0,0,0,0,0,0,0:\n999:3:5:70:6:3:10:0,0,0,0,0,0,0:\n",
        )
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        realm.npcs = Npcs::parse(&format!("{map}:250:2:876:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.dialogs.scripts =
            crate::scripts::Scripts::parse("876|-|0|ask:3771:9101\n876|-|9101|fight:999:1,999:2,999:3\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");
        realm.handle(&mut bow, "DC-1");
        realm.handle(&mut bow, "DR3771|9101");
        let fight = realm.fights.get(bow.fight.expect("the fight started")).expect("the fight");
        assert!(fight.scripted);
        let mut lives: Vec<i64> =
            fight.fighters.iter().filter(|f| f.template == Some(999)).map(|f| f.max_life).collect();
        lives.sort();
        assert_eq!(lives, vec![50, 60, 70], "one foe of each grade");
        assert_eq!(fight.fighters.len(), 4);
    }

    #[test]
    fn a_scripted_answer_without_a_rule_runs_the_dialog_table_actions_of_the_answer() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.npcs = Npcs::parse("1001:250:2:878:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse("N878:3786\nR3325:M190\n").unwrap();
        realm.dialogs.scripts = crate::scripts::Scripts::parse("878|-|0|ask:3787:3325,3326\n878|-|3326|end\n").unwrap();
        let quests = crate::quests::parse_table("Q190:878:\nS362:0:0::\nO783:discover:1:5\nO784:later:9\n").unwrap();
        assert!(realm.quest_books.table_mut().merge_missing(quests).is_empty());
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");
        let id = realm.characters.named("Bow").expect("Bow").id;
        realm.handle(&mut bow, "DC-1");
        let none = realm.handle(&mut bow, "DR3787|3326").messages;
        assert!(!none.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "054")), "{none:?}");
        assert_eq!(
            realm.quest_books.states(id),
            (vec![], vec![]),
            "an answer with a rule and no start changes nothing"
        );
        realm.handle(&mut bow, "DC-1");
        let started = realm.handle(&mut bow, "DR3787|3325").messages;
        assert!(
            started.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "054")),
            "the answer's M190 starts the quest: {started:?}"
        );
    }

    #[test]
    fn the_seeded_incarnam_catalog_plays_184_to_the_end_by_gathering() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        // one NPC on the start map, in file order: 869 (-1) (spec 31 §3, §19)
        realm.npcs = Npcs::parse("1001:250:2:869:7101:100:1:-1:-1:-1:,,,,:-1\n").unwrap();
        // 869 starts the quest (question 3710, answer 9101) and answers with a speech and no answers afterwards
        realm.dialogs = Dialogs::parse("N869:3710\nQ3710::9101\nR9101:M184\n").unwrap();
        // the two bring items and the two reward items the table needs to hand back
        realm.items = ItemTable::parse("289:10:1:1:0::\n421:10:1:1:0::\n6897:10:1:1:0::\n8537:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        // two gathering skills of job 2: skill 6 on object 1 (graphic 7500) gives 289, skill 7 on object 2 (graphic
        // 7501) gives 421; no tool is needed and the object comes back after 6 to 10 s (spec 45 §12)
        realm.gather = crate::jobs::GatherTable::parse(
            "6:2:1:0:289:10:6000:10000\n7:2:2:0:421:10:6000:10000\n",
            "2:none\n",
            "7500:1:633:1000\n7501:2:633:1000\n",
            "1:0\n2:100\n3:300\n4:600\n5:1000\n6:1500\n7:2000\n8:2500\n9:3000\n10:3500\n11:4000\n",
        )
        .unwrap();
        realm.maps.set_interactive(1001, vec![(200, 7500), (201, 7501)]);
        realm.gathering.jobs.learn(1, 2, 10, 0);
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);

        // the accept answer at 869 starts quest 184 on its first step
        realm.handle(&mut bow, "DC-1");
        assert_eq!(
            realm.handle(&mut bow, "DR3710|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("184".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+184;0;;0;0");

        // gather at least the six of 289 and the six of 421 the step asks for, instead of getting them from the
        // console; a gathering gives one or two at a time, so the last one may go past six
        let gathered = |realm: &Realm, model: u32| {
            realm.inventories.of("Bow").iter().find(|i| i.model == model).map_or(0, |i| i.quantity)
        };
        let mut now = 0u64;
        for (cell, skill, model) in [(200, 6, 289), (201, 7, 421)] {
            let mut tries = 0;
            while gathered(&realm, model) < 6 {
                realm.handle(&mut bow, &format!("GA500{cell};{skill}"));
                now += 15_000;
                tick(&mut realm, now);
                now += 15_000;
                tick(&mut realm, now);
                tries += 1;
                assert!(tries < 20, "the object of {model} keeps giving: {}", gathered(&realm, model));
            }
        }
        let before = (gathered(&realm, 289), gathered(&realm, 421));
        assert!(before.0 >= 6 && before.1 >= 6, "the bag holds at least the six of each: {before:?}");

        // talking to 869 with both items in the bag takes six of each, completes the step, finishes the quest and pays
        // 250 XP + 2 of 6897 + 1 of 8537
        let paid = realm.handle(&mut bow, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("6~289".into()) }), "{paid:?}");
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("6~421".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("184".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("184".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("250".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "021".into(), params: Some("2~6897".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "021".into(), params: Some("1~8537".into()) }).is_some(), "{paid:?}");
        realm.handle(&mut bow, "DV");
        // the six of each are gone and the reward items are in the bag; any extra gathered units stay
        assert_eq!(gathered(&realm, 289), before.0 - 6, "six of 289 are taken");
        assert_eq!(gathered(&realm, 421), before.1 - 6, "six of 421 are taken");
        let reward: Vec<(u32, u32)> = realm
            .inventories
            .of("Bow")
            .iter()
            .filter(|i| i.model == 6897 || i.model == 8537)
            .map(|i| (i.model, i.quantity))
            .collect();
        assert_eq!(reward, vec![(6897, 2), (8537, 1)], "the reward items are in the bag");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+184;1;;0;0");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(hero.xp, Some(2800 + 250), "the 250 XP of the reward is added to the 2800 floor of level 5");
        assert!(hero.level >= 2, "the character is at least level 2: {}", hero.level);
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_188_fight_with_a_real_spell() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // a single monster group with model 999, the monster of quest 188, carrying a real (low) life the low-level
        // spell has to take down, instead of a state override (spec 31 §3, §18)
        let table =
            crate::monsters::Table::parse("999:1:7001:100:a1120a:-1:501c1c:3\n", &format!("{map}:0:0:0:0::-1@999,1\n"))
                .unwrap()
                .with_sheets("999:1:3:5:6:3:10:0,0,0,0,0,0,0:\n")
                .unwrap()
                .with_rewards("999:1:200:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.dialogs = Dialogs::parse("N876:3771\nQ3771::9101\nR9101:M188\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 188), Some(358));

        // start the fight and take a place in it
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");

        // the monster is next to the character and the low-level spell takes its real life down: the fight ends (GE)
        // with no override of the monster's life
        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(999)).expect("the monster");
        target.cell = monster_cell;
        let won = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the real spell wins the fight: {won:?}"
        );
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 999 alone marks the objective: {won:?}"
        );
        assert!(bow.fight.is_none(), "the fight is over");

        // the fight was the last objective: the step is done, the quest is finished and the 25 XP are paid right away
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("188".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("25".into()) }).is_some(), "{won:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+188;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS188")), "QS188;0;0|358|778,1|||3771");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(hero.xp, Some(xp_after_fight(&won) + 25), "the 25 XP of the reward are added to the fight's");
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_188_fight_with_a_class_spell() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // a single monster group with model 999, the monster of quest 188, carrying a real (low) life the class
        // spell has to take down in two casts, instead of a state override (spec 31 §3, §18). Its AI is the blank
        // one (0), so it does nothing on its turn and the low-level character is not hit back.
        let table =
            crate::monsters::Table::parse("999:1:7001:100:a1120a:-1:501c1c:0\n", &format!("{map}:0:0:0:0::-1@999,1\n"))
                .unwrap()
                .with_sheets("999:1:3:6:6:3:10:0,0,0,0,0,0,0:\n")
                .unwrap()
                .with_rewards("999:1:200:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 2 (Bow's class), read from a populated table: 3 AP, range 1 to 6,
        // 4 of neutral damage — not the empty-table fallback of 10 — so the 6-life monster needs two casts (spec 43)
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        realm.dialogs = Dialogs::parse("N876:3771\nQ3771::9101\nR9101:M188\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 188), Some(358));

        // start the fight and take a place in it
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");

        // the monster is next to the character; the class spell takes 4 of its real 6 life, so it survives the first
        // cast (the empty-table fallback would take 10 and end the fight here)
        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(999)).expect("the monster");
        target.cell = monster_cell;
        let first = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 4-damage class spell leaves the 6-life monster alive: {first:?}"
        );
        let life = realm
            .fights
            .get(bow.fight.expect("the fight goes on"))
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(999))
            .map(|f| f.life)
            .expect("the monster");
        assert_eq!(life, 2, "the class spell took 4 of the monster's 6 life, not the fallback's 10: {first:?}");

        // the turn passes (the blank-AI monster does nothing) and comes back to the character with its AP restored
        let passed = realm.handle(&mut bow, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
            "the turn comes back to the character: {passed:?}"
        );

        // the second class cast takes the last 2 life: the fight ends (GE) with no override of the monster's life
        let won = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the second class spell wins the fight: {won:?}"
        );
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 999 alone marks the objective: {won:?}"
        );
        assert!(bow.fight.is_none(), "the fight is over");

        // the fight was the last objective: the step is done, the quest is finished and the 25 XP are paid right away
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("188".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("25".into()) }).is_some(), "{won:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+188;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS188")), "QS188;0;0|358|778,1|||3771");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(hero.xp, Some(xp_after_fight(&won) + 25), "the 25 XP of the reward are added to the fight's");
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_188_fight_against_a_monster_that_fights_back() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // the monster of quest 188 with a real AI (ia 1): it moves and casts on its turn instead of the blank one (0),
        // so the low-level character wins while the monster fights back (spec 31 §3, §18; spec 44)
        let table =
            crate::monsters::Table::parse("999:1:7001:100:a1120a:-1:501c1c:1\n", &format!("{map}:0:0:0:0::-1@999,1\n"))
                .unwrap()
                .with_sheets("999:1:3:6:6:3:10:0,0,0,0,0,0,0:8@1\n")
                .unwrap()
                .with_rewards("999:1:200:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 2 (Bow's class), 3 AP, range 1 to 6, 4 of neutral damage, and the
        // monster's own spell (type 0, attack) that does 1 of damage, so the low-level character is not brought to 0
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n8:1:3:1:6:0:100,1,1\n")
            .unwrap()
            .with_types("7:0\n8:0\n")
            .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        realm.dialogs = Dialogs::parse("N876:3771\nQ3771::9101\nR9101:M188\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 188), Some(358));

        // start the fight and take a place in it
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");

        // the monster is next to the character; the first class cast takes 4 of its real 6 life, so it survives
        let monster_cell = grid.neighbor(mine, 1, true);
        let life_before = realm.characters.named("Bow").expect("Bow").life.unwrap_or(i64::MAX);
        {
            let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
            let target = fight.fighters.iter_mut().find(|f| f.template == Some(999)).expect("the monster");
            target.cell = monster_cell;
        }
        let first = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 4-damage class spell leaves the 6-life monster alive: {first:?}"
        );
        let life = realm
            .fights
            .get(bow.fight.expect("the fight goes on"))
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(999))
            .map(|f| f.life)
            .expect("the monster");
        assert_eq!(life, 2, "the class spell took 4 of the monster's 6 life: {first:?}");

        // the turn passes and the monster plays on its own (ia 1): it takes its turn, then the turn comes back to the
        // character, which is still unharmed because the monster's low spell does no harm here
        let passed = realm.handle(&mut bow, "Gt").messages;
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
        let won = realm.handle(&mut bow, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the second class spell wins the fight: {won:?}"
        );
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 999 alone marks the objective: {won:?}"
        );
        assert!(bow.fight.is_none(), "the fight is over");

        // the fight was the last objective: the step is done, the quest is finished and the 25 XP are paid right away
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("188".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("25".into()) }).is_some(), "{won:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+188;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS188")), "QS188;0;0|358|778,1|||3771");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert_eq!(hero.xp, Some(xp_after_fight(&won) + 25), "the 25 XP of the reward are added to the fight's");
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_174_fight_with_a_real_spell() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // a walkable cell for the fixed group, so the character can land on it and fight
        let cell = (0..grid.count() as i32).find(|c| *c != from && grid.walkable(*c, false)).expect("a walkable cell");
        // one fixed group with the four monsters of quest 174, each carrying a real (low) life the low-level spell has to
        // take down, instead of a state override (spec 31 §3, §14)
        let table = crate::monsters::Table::parse(
            "976:1:7001:100:a1120a:-1:501c1c:3\n974:1:7002:120:ffffff:-1:-1:4\n971:1:7003:120:ffffff:-1:-1:4\n980:1:7004:120:ffffff:-1:-1:4\n",
            &format!("{map}:0:0:0:0::{}@976,1|974,1|971,1|980,1\n", cell),
        )
        .unwrap()
        .with_sheets(
            "976:1:3:5:6:3:10:0,0,0,0,0,0,0:\n974:1:4:5:6:3:5:0,0,0,0,0,0,0:\n971:1:4:5:6:3:5:0,0,0,0,0,0,0:\n980:1:4:5:6:3:5:0,0,0,0,0,0,0:\n",
        )
        .unwrap()
        .with_rewards("976:1:200:50:70\n974:1:300:10:10\n971:1:300:10:10\n980:1:300:10:10\n")
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.items = ItemTable::parse("8536:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 174), Some(333));

        // start the fight and take a place in it
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");

        // the walkable cells within the low-level spell's reach of the character, nearest first
        let near = |n: usize| -> Vec<i32> {
            let mut cells: Vec<i32> = (0..grid.count() as i32)
                .filter(|c| *c != mine && grid.walkable(*c, false) && grid.distance(mine, *c) <= 6)
                .collect();
            cells.sort_by_key(|c| grid.distance(mine, *c));
            cells.truncate(n);
            cells
        };

        // the four monsters stand on four cells in reach, each with its real low life
        let spots = near(4);
        assert_eq!(spots.len(), 4, "four cells in reach: {spots:?}");
        {
            let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
            for (fighter, spot) in fight.fighters.iter_mut().filter(|f| f.team == 1).zip(spots.iter()) {
                fighter.cell = *spot;
            }
        }

        // two real casts (6 AP / 3 AP each) take two monsters down; the turn passes and the monsters play
        let first = realm.handle(&mut bow, &format!("GA3007;{}", spots[0])).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "two monsters are still up: {first:?}"
        );
        realm.handle(&mut bow, &format!("GA3007;{}", spots[1]));
        let passed = realm.handle(&mut bow, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
            "the turn comes back to the character: {passed:?}"
        );

        // the last two fall to two more real casts and the fight ends (GE) with no override of the monsters' life
        let rest = near(2);
        {
            let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
            for (fighter, spot) in fight.fighters.iter_mut().filter(|f| f.team == 1 && f.life > 0).zip(rest.iter()) {
                fighter.cell = *spot;
            }
        }
        realm.handle(&mut bow, &format!("GA3007;{}", rest[0]));
        let won = realm.handle(&mut bow, &format!("GA3007;{}", rest[1])).messages;
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the real spells win the fight: {won:?}"
        );
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("174".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("174".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("370".into()) }).is_some(), "{won:?}");
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))),
            "the reward item enters the bag: {won:?}"
        );
        assert!(bow.fight.is_none(), "the fight is over");

        // all four objectives are done, the quest is finished and the reward is paid
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+174;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS174")), "QS174;0;0|333|1741,1;1742,1;1743,1;1744,1|||3573");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert!(hero.xp >= Some(370), "the 370 XP of the reward is added on top of the fight: {:?}", hero.xp);
        let bag: Vec<(u32, u32)> = realm.inventories.of("Bow").iter().map(|i| (i.model, i.quantity)).collect();
        assert_eq!(bag, vec![(8536, 1)], "the reward item 8536 is in the bag");
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_174_fight_with_a_class_spell() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // a walkable cell for the fixed group, so the character can land on it and fight
        let cell = (0..grid.count() as i32).find(|c| *c != from && grid.walkable(*c, false)).expect("a walkable cell");
        // one fixed group with the four monsters of quest 174, each carrying a real (low) life of 6 the class spell
        // has to take down in two casts, instead of a state override (spec 31 §3, §14). Their AI is the blank one
        // (0), so they do nothing on their turn and the low-level character is not hit back.
        let table = crate::monsters::Table::parse(
            "976:1:7001:100:a1120a:-1:501c1c:0\n974:1:7002:120:ffffff:-1:-1:0\n971:1:7003:120:ffffff:-1:-1:0\n980:1:7004:120:ffffff:-1:-1:0\n",
            &format!("{map}:0:0:0:0::{}@976,1|974,1|971,1|980,1\n", cell),
        )
        .unwrap()
        .with_sheets(
            "976:1:3:6:6:3:10:0,0,0,0,0,0,0:\n974:1:4:6:6:3:5:0,0,0,0,0,0,0:\n971:1:4:6:6:3:5:0,0,0,0,0,0,0:\n980:1:4:6:6:3:5:0,0,0,0,0,0,0:\n",
        )
        .unwrap()
        .with_rewards("976:1:200:50:70\n974:1:300:10:10\n971:1:300:10:10\n980:1:300:10:10\n")
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 2 (Bow's class), read from a populated table: 3 AP, range 1 to 6,
        // 4 of neutral damage — not the empty-table fallback of 10 — so each 6-life monster needs two casts (spec 43)
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        realm.items = ItemTable::parse("8536:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 174), Some(333));

        // start the fight and take a place in it
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");

        // the walkable cells within the class spell's reach of the character, nearest first
        let near = |n: usize| -> Vec<i32> {
            let mut cells: Vec<i32> = (0..grid.count() as i32)
                .filter(|c| *c != mine && grid.walkable(*c, false) && grid.distance(mine, *c) <= 6)
                .collect();
            cells.sort_by_key(|c| grid.distance(mine, *c));
            cells.truncate(n);
            cells
        };

        // the four monsters stand on four cells in reach, each with its real low life
        let spots = near(4);
        assert_eq!(spots.len(), 4, "four cells in reach: {spots:?}");
        {
            let fight = realm.fights.get_mut(bow.fight.expect("the fight goes on")).expect("the fight goes on");
            for (fighter, spot) in fight.fighters.iter_mut().filter(|f| f.team == 1).zip(spots.iter()) {
                fighter.cell = *spot;
            }
        }

        // turn 1: the first class cast takes 4 of the 6 life of the first monster, not the fallback's 10, so it
        // survives; the second cast of the turn (6 AP / 3 AP each) hits the second monster
        let first = realm.handle(&mut bow, &format!("GA3007;{}", spots[0])).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 4-damage class spell leaves the 6-life monster alive: {first:?}"
        );
        let life = realm
            .fights
            .get(bow.fight.expect("the fight goes on"))
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(976))
            .map(|f| f.life)
            .expect("the monster");
        assert_eq!(life, 2, "the class spell took 4 of the monster's 6 life, not the fallback's 10: {first:?}");
        realm.handle(&mut bow, &format!("GA3007;{}", spots[1]));
        let passed = realm.handle(&mut bow, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
            "the turn comes back to the character: {passed:?}"
        );

        // turn 2: two more class casts finish the first two monsters; the last two are still up
        realm.handle(&mut bow, &format!("GA3007;{}", spots[0]));
        let still = realm.handle(&mut bow, &format!("GA3007;{}", spots[1])).messages;
        assert!(
            !still.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "two monsters are still up: {still:?}"
        );
        realm.handle(&mut bow, "Gt");

        // turn 3: two class casts take 4 of the 6 life of each of the last two monsters
        realm.handle(&mut bow, &format!("GA3007;{}", spots[2]));
        realm.handle(&mut bow, &format!("GA3007;{}", spots[3]));
        realm.handle(&mut bow, "Gt");

        // turn 4: the last two fall to two more class casts and the fight ends (GE) with no life override
        realm.handle(&mut bow, &format!("GA3007;{}", spots[2]));
        let won = realm.handle(&mut bow, &format!("GA3007;{}", spots[3])).messages;
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the class spells win the fight: {won:?}"
        );
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("174".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("174".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("370".into()) }).is_some(), "{won:?}");
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))),
            "the reward item enters the bag: {won:?}"
        );
        assert!(bow.fight.is_none(), "the fight is over");

        // all four objectives are done, the quest is finished and the reward is paid
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+174;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS174")), "QS174;0;0|333|1741,1;1742,1;1743,1;1744,1|||3573");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert!(hero.xp >= Some(370), "the 370 XP of the reward is added on top of the fight: {:?}", hero.xp);
        let bag: Vec<(u32, u32)> = realm.inventories.of("Bow").iter().map(|i| (i.model, i.quantity)).collect();
        assert_eq!(bag, vec![(8536, 1)], "the reward item 8536 is in the bag");
    }

    #[test]
    fn the_seeded_incarnam_catalog_wins_the_174_fight_against_monsters_that_fight_back() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // a walkable cell for the fixed group, so the character can land on it and fight
        let cell = (0..grid.count() as i32).find(|c| *c != from && grid.walkable(*c, false)).expect("a walkable cell");
        // the four monsters of quest 174 with a real AI (ia 1) and their own low attack spell (1 of damage), so they
        // move and cast on their turn instead of the blank one (0) and the low-level character wins while they fight
        // back (spec 31 §3, §14; spec 44)
        let table = crate::monsters::Table::parse(
            "976:1:7001:100:a1120a:-1:501c1c:1\n974:1:7002:120:ffffff:-1:-1:1\n971:1:7003:120:ffffff:-1:-1:1\n980:1:7004:120:ffffff:-1:-1:1\n",
            &format!("{map}:0:0:0:0::{}@976,1|974,1|971,1|980,1\n", cell),
        )
        .unwrap()
        .with_sheets(
            "976:1:3:6:6:3:10:0,0,0,0,0,0,0:8@1\n974:1:4:6:6:3:5:0,0,0,0,0,0,0:8@1\n971:1:4:6:6:3:5:0,0,0,0,0,0,0:8@1\n980:1:4:6:6:3:5:0,0,0,0,0,0,0:8@1\n",
        )
        .unwrap()
        .with_rewards("976:1:200:50:70\n974:1:300:10:10\n971:1:300:10:10\n980:1:300:10:10\n")
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 2 (Bow's class), 3 AP, range 1 to 6, 4 of neutral damage, and the
        // monster's own spell (type 0, attack) that does 1 of damage, so the low-level character is not brought to 0
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n8:1:3:1:6:0:100,1,1\n")
            .unwrap()
            .with_types("7:0\n8:0\n")
            .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        realm.items = ItemTable::parse("8536:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");

        let bow_id = realm.characters.named("Bow").expect("Bow").id;
        assert_eq!(realm.quest_books.begin(bow_id, 174), Some(333));

        // start the fight and take a place in it
        realm.handle(&mut bow, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut bow, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");
        let fight = bow.fight.expect("the fight goes on");

        // the walkable cells within the class spell's reach of the character, nearest first
        let near = |n: usize| -> Vec<i32> {
            let mut cells: Vec<i32> = (0..grid.count() as i32)
                .filter(|c| *c != mine && grid.walkable(*c, false) && grid.distance(mine, *c) <= 6)
                .collect();
            cells.sort_by_key(|c| grid.distance(mine, *c));
            cells.truncate(n);
            cells
        };

        // the four monsters stand on four cells in reach, each with its real low life
        let spots = near(4);
        assert_eq!(spots.len(), 4, "four cells in reach: {spots:?}");
        {
            let fight = realm.fights.get_mut(fight).expect("the fight goes on");
            for (fighter, spot) in fight.fighters.iter_mut().filter(|f| f.team == 1).zip(spots.iter()) {
                fighter.cell = *spot;
            }
        }

        // the current cells of the monsters still up, so the next cast follows them as they move (no life override)
        let living_cells = |realm: &Realm| -> Vec<i32> {
            let mut cells: Vec<i32> = realm
                .fights
                .get(fight)
                .expect("the fight goes on")
                .fighters
                .iter()
                .filter(|f| f.team == 1 && f.life > 0)
                .map(|f| f.cell)
                .collect();
            cells.sort();
            cells
        };

        // turn 1: two class casts (6 AP / 3 AP each) take 4 then the last 2 of the first monster's 6 life; it falls,
        // the turn passes and the three monsters left play on their own before the turn comes back
        let life_before = realm.characters.named("Bow").expect("Bow").life.unwrap_or(i64::MAX);
        let first = living_cells(&realm);
        let first_cast = realm.handle(&mut bow, &format!("GA3007;{}", first[0])).messages;
        assert!(
            !first_cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 4-damage class spell leaves the 6-life monster alive: {first_cast:?}"
        );
        realm.handle(&mut bow, &format!("GA3007;{}", first[0]));
        let passed = realm.handle(&mut bow, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id != 1)),
            "the monsters took their turn: {passed:?}"
        );
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
            "the turn comes back to the character after the monsters play: {passed:?}"
        );
        let life_after = realm.characters.named("Bow").expect("Bow").life.unwrap_or(i64::MAX);
        assert!(
            life_after > 0 && life_after >= life_before.saturating_sub(3),
            "the low-level character survives the monsters' turn ({life_before} -> {life_after})"
        );

        // turns 2 and 3: one monster falls to two class casts each turn, the rest move and cast back
        for _ in 0..2 {
            let target = living_cells(&realm)[0];
            realm.handle(&mut bow, &format!("GA3007;{target}"));
            realm.handle(&mut bow, &format!("GA3007;{target}"));
            let passed = realm.handle(&mut bow, "Gt").messages;
            assert!(
                passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id != 1)),
                "the monsters took their turn: {passed:?}"
            );
            assert!(
                passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == 1)),
                "the turn comes back to the character: {passed:?}"
            );
            assert!(
                realm.characters.named("Bow").expect("Bow").life.unwrap_or(i64::MAX) > 0,
                "the low-level character is still standing"
            );
        }

        // turn 4: the last monster falls to two more class casts and the fight ends (GE) with no life override
        let last = living_cells(&realm);
        assert_eq!(last.len(), 1, "one monster is left: {last:?}");
        realm.handle(&mut bow, &format!("GA3007;{}", last[0]));
        let won = realm.handle(&mut bow, &format!("GA3007;{}", last[0])).messages;
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the class spells win the fight: {won:?}"
        );
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("174".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("174".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("370".into()) }).is_some(), "{won:?}");
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))),
            "the reward item enters the bag: {won:?}"
        );
        assert!(bow.fight.is_none(), "the fight is over");

        // all four objectives are done, the quest is finished and the reward is paid
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+174;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS174")), "QS174;0;0|333|1741,1;1742,1;1743,1;1744,1|||3573");
        let hero = realm.characters.named("Bow").expect("Bow");
        assert!(hero.xp >= Some(370), "the 370 XP of the reward is added on top of the fight: {:?}", hero.xp);
        let bag: Vec<(u32, u32)> = realm.inventories.of("Bow").iter().map(|i| (i.model, i.quantity)).collect();
        assert_eq!(bag, vec![(8536, 1)], "the reward item 8536 is in the bag");
    }

    #[test]
    fn a_newborn_character_plays_the_first_incarnam_quest_to_level_two() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // one fixed group with model 973, the class monster of quest 172, carrying a real (low) life of 6 the class
        // spell has to take down in two casts, instead of a state override (spec 31 §3, §11). Its AI is the blank one
        // (0), so it does nothing on its turn and the low-level newborn is not hit back.
        let table =
            crate::monsters::Table::parse("973:1:7001:100:a1120a:-1:501c1c:0\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:3:6:6:3:10:0,0,0,0,0,0,0:\n")
                .unwrap()
                .with_rewards("973:1:200:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 2 (the newborn's class), read from a populated table: 3 AP, range 1 to
        // 6, 4 of neutral damage — not the empty-table fallback of 10 — so the 6-life monster needs two casts (spec 43)
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }

        // a brand-new character is created on the account and born on the Incarnam start map
        let mut eden = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut eden, &format!("AT{ticket}"));
        let created = realm.handle(&mut eden, &create_line("Eden", 2)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let eden_id = realm.characters.named("Eden").expect("Eden").id;
        realm.handle(&mut eden, &format!("AS{}", eden_id.0));
        realm.handle(&mut eden, "GC1");
        let born = realm.handle(&mut eden, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(eden_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), as the other 172 tests do
        realm.npcs = crate::npcs::Npcs::default();
        // win the fight alone against model 973 with the real class spell (two casts), no life override
        realm.handle(&mut eden, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut eden, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut eden, &format!("Gp{mine}"));
        realm.handle(&mut eden, "GR1");
        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(eden.fight.expect("the fight goes on")).expect("the fight goes on");
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(973)).expect("the monster");
        target.cell = monster_cell;
        let first = realm.handle(&mut eden, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 4-damage class spell leaves the 6-life monster alive: {first:?}"
        );
        let passed = realm.handle(&mut eden, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == eden_id.0)),
            "the turn comes back to the newborn: {passed:?}"
        );
        let won = realm.handle(&mut eden, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the second class spell wins the fight: {won:?}"
        );
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 973 alone marks the objective: {won:?}"
        );
        assert!(eden.fight.is_none(), "the fight is over");

        // talking to 843 completes the quest and pays the 105 XP: the newborn levels up
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let paid = realm.handle(&mut eden, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0");
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.xp, Some(xp_before + 105), "the newborn's 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn levels up: {}", hero.level);
    }

    #[test]
    fn a_newborn_character_finishes_the_first_quest_and_enters_the_first_dungeon() {
        // real key and dungeon line of spec 50 §2; the keeper is the real NPC model 886 (spec 50 §2)
        const KEY: u32 = 8545;
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        let room = 10360;
        // the start map and the first dungeon room share the one synthetic grid, so the newborn walks on the start map
        // and the keeper can drop it on a walkable cell of the room (spec 31 §3, §11; spec 50 §2)
        realm.maps = MapIndex::with(&[(map, "synthetic", "ab"), (room, "synthetic", "")]);
        realm.maps.set_grid(map, grid.clone());
        realm.maps.set_grid(room, grid.clone());
        // one fixed group with model 973, the class monster of quest 172, carrying a real (low) life of 6 the class
        // spell takes down in two casts; its AI is the blank one (0), so the low-level newborn is not hit back
        let table =
            crate::monsters::Table::parse("973:1:7001:100:a1120a:-1:501c1c:0\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:3:6:6:3:10:0,0,0,0,0,0,0:\n")
                .unwrap()
                .with_rewards("973:1:200:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the low-level starting spell of breed 2 (the newborn's class): 3 AP, range 1 to 6, 4 of neutral damage (spec 43)
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        // the class dialogue of quest 172 (NPC 843) and the keeper of the first dungeon (model 886, direct form)
        realm.dialogs = Dialogs::parse(
            "N843:3540\nQ3540::9101\nR9101:M172\nN886:9201\nQ9201::9202\nR9202:P3828\nQ3828:7:9500;9501\n",
        )
        .unwrap();
        realm.dungeons =
            crate::dungeons::Dungeons::parse(&format!("E886:3828:{KEY}:3358:3358:{room}:{from}:1\n")).unwrap();
        realm.items = ItemTable::parse(&format!("{KEY}:10:1:1:40::\n")).unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }

        // a brand-new character is created on the account and born on the Incarnam start map
        let mut eden = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut eden, &format!("AT{ticket}"));
        let created = realm.handle(&mut eden, &create_line("Eden", 2)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let eden_id = realm.characters.named("Eden").expect("Eden").id;
        realm.handle(&mut eden, &format!("AS{}", eden_id.0));
        realm.handle(&mut eden, "GC1");
        let born = realm.handle(&mut eden, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(eden_id.0 as u64, tx);

        // NPC 843 (the class teacher) stands on the map, actor -1; its accept answer starts quest 172
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );

        // clear the map for the walk to the group, win the fight alone with the real class spell (two casts), no override
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut eden, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut eden, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group).expect("a cell of the team");
        realm.handle(&mut eden, &format!("Gp{mine}"));
        realm.handle(&mut eden, "GR1");
        let monster_cell = grid.neighbor(mine, 1, true);
        let fight = realm.fights.get_mut(eden.fight.expect("the fight goes on")).expect("the fight goes on");
        let target = fight.fighters.iter_mut().find(|f| f.template == Some(973)).expect("the monster");
        target.cell = monster_cell;
        let first = realm.handle(&mut eden, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            !first.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the 4-damage class spell leaves the 6-life monster alive: {first:?}"
        );
        let passed = realm.handle(&mut eden, "Gt").messages;
        assert!(
            passed.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == eden_id.0)),
            "the turn comes back to the newborn: {passed:?}"
        );
        let won = realm.handle(&mut eden, &format!("GA3007;{monster_cell}")).messages;
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the second class spell wins the fight: {won:?}"
        );
        assert!(eden.fight.is_none(), "the fight is over");

        // talking to 843 completes quest 172 and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let paid = realm.handle(&mut eden, "DC-1").messages;
        assert!(
            paid.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "056")),
            "completing 172 sends Im056: {paid:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0");
        assert!(
            realm.characters.named("Eden").expect("Eden").level >= 2,
            "the newborn levels up after the first quest"
        );
        assert_eq!(realm.handle(&mut eden, "DV").messages, vec![ServerMessage::DialogEnded], "close the class dialog");

        // the newborn reaches the first dungeon: the keeper (model 886) offers the key answer, takes the key and goes
        // to the first room (spec 50 §2)
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:886:7104:100:0:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.inventories.add("Eden", KEY, 1, "");
        let opened = realm.handle(&mut eden, "DC-1").messages;
        assert!(
            opened.iter().any(|m| matches!(
                m,
                ServerMessage::DialogQuestion { question, answers, .. }
                    if *question == 3828 && answers == &vec![3358u32]
            )),
            "the keeper offers the key answer: {opened:?}"
        );
        let entered = realm.handle(&mut eden, "DR3828|3358").messages;
        assert!(
            entered.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == room)),
            "the newborn enters the first room: {entered:?}"
        );
        assert_eq!(realm.place_of(eden_id.0), Some((room, from)), "the newborn stands in the first room");
        assert!(realm.inventories.of("Eden").is_empty(), "the key is spent");
    }

    #[test]
    fn a_newborn_character_chains_the_first_eleven_incarnam_quests() {
        // How far the newborn gets: all eleven links, 172 through 188. Every fight uses the monsters' real sheets
        // (spec 31 §3, fight data, §56-64, §167; spec 44 §1) and the class-8 level-1 spell 143 (spec 41 §4l, §4m); the newborn
        // walks the fight grid to each monster (no cell is rewritten) and wins with the data-pack blank AI (0).
        let (mut realm, grid, from) = walking();
        let here = realm.start.0;
        let other = 10307;
        // a cell to leave by and a walkable pair on the far map, so the newborn discovers 10307 on foot (quest 173)
        let (_, away, _) = neighbours(&grid, from).into_iter().find(|n| n.2).expect("a cell to leave by");
        let (land, hop) = landing(&grid, away);
        let mut index = MapIndex::with(&[(here, "synthetic", "ab"), (other, "other", "cd"), (10360, "room", "")]);
        index.set_grid(here, grid.clone());
        index.set_grid(other, grid.clone());
        index.set_grid(10360, grid.clone());
        let exits = crate::maps::parse_exits(&format!(
            "{here}:{away}>{other}:{land}\n{other}:{hop}>{here}:{land}\n{here}:{hop}>{other}:{land}\n"
        ))
        .unwrap();
        realm.maps = index.with_exits(exits).unwrap();
        // grade 1 of 973, the class monster of quest 172, as the data pack writes it (spec 31 §3, §52; spec 41 §4l,
        // §4m; spec 44 §1): `monstros.txt` `973:1:1571:100:-1:-1:-1:1` (8 fields, so the AI stays 0) and
        // `monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1` (life 15, 4 PA, 2 PM, spells 250
        // and 259 at level 1). The map does not fix the group's cell (spec 31 §3, fight data).
        let table =
            crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{here}:0:0:0:0::-1@973,1\n"))
                .unwrap()
                .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
                .unwrap()
                .with_rewards("973:1:50:50:70\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(here, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the level-1 starting spell of breed 8 (the newborn's class), as the tables write them (spec 41 §4l, §4m):
        // `feiticos-classe.txt` `8:143:1:1`; `feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (4 PA, range 1, 1 to 2 of
        // neutral damage), and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        // the class dialogue of 172 (NPC 843), the delivery dialogue of 173 (NPC 846) and the accept dialogue of 174
        // (NPC 847) (spec 31 §3, §11, §13, §14)
        realm.dialogs = Dialogs::parse(
            "N843:3540\nQ3540::9101\nR9101:M172\nN846:3567\nQ3567::9103;9104\nR9103:M173\nR9104:A173\n\
             N847:3573\nQ3573::9105\nR9105:M174\n",
        )
        .unwrap();
        realm.items = ItemTable::parse("384:10:1:1:0::\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }

        // a brand-new character is created and born on the Incarnam start map
        let mut eden = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut eden, &format!("AT{ticket}"));
        let created = realm.handle(&mut eden, &create_line("Eden", 8)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let eden_id = realm.characters.named("Eden").expect("Eden").id;
        realm.handle(&mut eden, &format!("AS{}", eden_id.0));
        realm.handle(&mut eden, "GC1");
        let born = realm.handle(&mut eden, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(eden_id.0 as u64, tx);

        // quest 172: the accept answer of the class dialogue starts it on its first step
        realm.npcs = crate::npcs::Npcs::parse(&format!("{here}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut eden, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut eden, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = eden.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 PM, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut eden, &format!("Gp{mine}"));
        realm.handle(&mut eden, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut walked = false;
        for _ in 0..80 {
            if eden.fight.is_none() {
                break;
            }
            let fight_id = eden.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut eden, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = eden.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut eden, &format!("GA300143;{foe}")).messages;
                if eden.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, eden.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 143 takes life off the sheet's monster: {cast:?}");
            }
            if eden.fight.is_some() {
                realm.handle(&mut eden, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(eden.fight.is_none(), "the fight is over");
        assert_eq!(wrote(&realm.handle(&mut eden, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes 172 and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{here}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_172 = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let paid = realm.handle(&mut eden, "DC-1").messages;
        assert!(
            paid.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "056")),
            "completing 172 sends Im056: {paid:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0");
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.xp, Some(xp_172 + 105), "the newborn's 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
        realm.handle(&mut eden, "DV");

        // quest 173: the accept answer of NPC 846 starts it on the same map, after 172 is finished
        realm.npcs = crate::npcs::Npcs::parse(&format!("{here}:250:2:846:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3567|9103").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("173".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0|173;0;;0;0");

        // talking again with 846 takes the three items, marks the objective and pays 120 XP + 150 kamas
        realm.inventories.give("Eden", 384, 3, "");
        let xp_173 = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let kamas_173 = realm.characters.named("Eden").expect("Eden").kamas;
        let delivered = realm.handle(&mut eden, "DC-1").messages;
        assert!(
            delivered.contains(&ServerMessage::Info { code: "022".into(), params: Some("3~384".into()) }),
            "{delivered:?}"
        );
        assert!(
            delivered.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "08")),
            "{delivered:?}"
        );
        assert!(
            delivered.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "045")),
            "{delivered:?}"
        );
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!((hero.xp, hero.kamas), (Some(xp_173 + 120), kamas_173 + 150), "120 XP + 150 kamas");

        // the other answer moves the finished step to the next one (discover 10307)
        assert_eq!(realm.handle(&mut eden, "DR3567|9104").messages, vec![ServerMessage::DialogEnded]);
        assert_eq!(wrote(&realm.handle(&mut eden, "QS173")), "QS173;0;0|346|1732,0|332|");

        // arriving on 10307 on foot marks the discover objective, finishes 173 and pays the last 25 XP. The newborn
        // is not on its first cell after the 172 fight, so the walk starts from where it actually stands.
        let xp_173b = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let (map_now, cell_now) = realm.place_of(eden_id.0).expect("the newborn stands on the map");
        assert_eq!(map_now, here, "the newborn is still on the Incarnam map");
        let arrived = finish_walk(&mut realm, &mut eden, &grid, cell_now, away);
        assert_eq!(
            arrived.messages[0],
            ServerMessage::MapData { map: MapId(other), data: MapDate("other".into()), key: MapKey("cd".into()) },
            "{arrived:?}"
        );
        assert!(
            arrived.messages.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "056")),
            "finishing 173 sends Im056: {arrived:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0|173;1;;0;0");
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.xp, Some(xp_173b + 25), "the last 25 XP of 173 is added");
        assert!(hero.level >= 2, "the newborn has climbed the first two quests: {}", hero.level);

        // quest 174: with 173 finished, the newborn reaches the third link of the chain — the accept answer of NPC 847
        // (which stands on 10307, where 173 ended) starts 174 on its first step (spec 31 §3, §14; spec 41 §26)
        realm.npcs = crate::npcs::Npcs::parse(&format!("{other}:250:2:847:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3573|9105").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("174".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0|173;1;;0;0|174;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut eden, "QS174")), "QS174;0;0|333|1741,0;1742,0;1743,0;1744,0|||3573");

        // finish the third quest: the newborn stands on 10307, where 174 was accepted. A fixed group of its four
        // monsters (976, 974, 971, 980) stands on a walkable cell there, with the life, PA, PM and spells of their
        // real sheets (spec 31 §3, §14, §167; spec 41 §4l, §4m; spec 44 §1). Their AI is the blank one (0, the
        // data-pack fallback), so the newborn is not hit back while it walks to each and casts the class spell.
        realm.npcs = crate::npcs::Npcs::default();
        realm.items = ItemTable::parse("384:10:1:1:0::\n8536:10:1:1:0::\n").unwrap();
        let cells: Vec<i32> = (0..grid.count() as i32).filter(|c| grid.walkable(*c, false)).collect();
        let adjacent = |a: i32, b: i32| (0..8u8).any(|d| grid.neighbor(a, d, false) == b);
        // the most open cell (most fight-walkable neighbours) not next to the arrival cell, so the fight engine can
        // place the four monsters on cells the newborn reaches on foot
        let group_cell = cells
            .into_iter()
            .filter(|c| *c != land && !adjacent(*c, land))
            .max_by_key(|c| (0..8u8).filter(|d| grid.walkable(grid.neighbor(*c, *d, false), true)).count())
            .expect("a walkable cell for the group");
        // grade 1 of the four monsters, as the data pack writes them (spec 31 §3, fight data): `monstros.txt` gives the
        // eight-field template (so the AI stays 0) and `monstros-fichas.txt` the life, PA, PM and spells
        let table = crate::monsters::Table::parse(
            "976:1:1567:100:-1:-1:-1:5\n974:1:1572:100:-1:-1:-1:1\n971:1:1566:100:-1:-1:-1:3\n980:1:1561:100:-1:-1:-1:4\n",
            &format!("{other}:0:0:0:0::{group_cell}@976,1|974,1|971,1|980,1\n"),
        )
        .unwrap()
        .with_sheets(
            "976:1:5:25:4:2:20:5,-9,-9,10,1,0,0:212@1,213@1\n974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1\n971:1:3:20:5:3:10:0,0,0,0,0,1,1:247@1\n980:1:4:10:4:3:10:5,-10,5,-10,5,0,0:220@1,219@1\n",
        )
        .unwrap()
        .with_rewards("976:1:200:50:70\n974:1:300:10:10\n971:1:300:10:10\n980:1:300:10:10\n")
        .unwrap();
        // the four monsters' own spells at level 1 (spec 31 §3, fight data); the class 8 spell 143 stays above
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n212:1:3:1:5:1:101,1,-1|96,1,2\n213:1:3:1:1:1:97,2,4\n325:1:3:1:1:1:97,1,5\n247:1:3:1:1:1:97,1,4\n220:1:4:1:1:1:100,2,5|101,1,-1|127,1,-1\n219:1:4:1:3:1:97,3,-1\n",
        )
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());

        // walk from where the newborn actually stands to the group, start the fight and take a place in it
        let (_, cell_now) = realm.place_of(eden_id.0).expect("the newborn stands on the map");
        let walked = realm.handle(&mut eden, &format!("GA001{}", walk_to(&grid, cell_now, group_cell)));
        let action = walked
            .messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::Movement { action, .. } => Some(*action),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the walk is accepted: {walked:?} (from {cell_now}, group {group_cell})"));
        let fought = realm.handle(&mut eden, &format!("GKK{action}")).messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != group_cell).expect("a cell of the team");
        realm.handle(&mut eden, &format!("Gp{mine}"));
        realm.handle(&mut eden, "GR1");

        // the newborn walks the fight grid to each monster (their cells are never rewritten) and casts the class spell
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monsters: Vec<i32> =
                fight.fighters.iter().filter(|f| f.team == 1 && f.life > 0).map(|f| f.cell).collect();
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monsters, occupied)
        };
        let mut strolled = false;
        let mut won: Vec<ServerMessage> = Vec::new();
        for _ in 0..1200 {
            if eden.fight.is_none() {
                break;
            }
            {
                let fight_id = eden.fight.expect("the fight goes on");
                let (mine, mp, monsters, occupied) = snapshot(&realm, fight_id);
                if monsters.is_empty() {
                    break;
                }
                let target =
                    monsters.iter().copied().min_by_key(|cell| grid.distance(mine, *cell)).expect("a living monster");
                if grid.distance(mine, target) != 1 {
                    if let Some(path) = fight_step(&grid, &occupied, mine, target, mp) {
                        let moved = realm.handle(&mut eden, &format!("GA001{path}")).messages;
                        assert!(
                            moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                            "the newborn walks the fight grid: {moved:?}"
                        );
                        strolled = true;
                    }
                }
            }
            if eden.fight.is_none() {
                break;
            }
            {
                let fight_id = eden.fight.expect("the fight goes on");
                let (mine, _, monsters, _) = snapshot(&realm, fight_id);
                if let Some(target) = monsters
                    .iter()
                    .copied()
                    .filter(|cell| grid.distance(mine, *cell) == 1)
                    .min_by_key(|cell| grid.distance(mine, *cell))
                {
                    won = realm.handle(&mut eden, &format!("GA300143;{target}")).messages;
                }
            }
            if eden.fight.is_some() {
                won = realm.handle(&mut eden, "Gt").messages;
            }
        }
        assert!(strolled, "the newborn reached the monsters by walking");
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the class spells win the 174 fight: {won:?}"
        );
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("174".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("174".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("370".into()) }).is_some(), "{won:?}");
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))),
            "the reward item enters the bag: {won:?}"
        );
        assert!(eden.fight.is_none(), "the fight is over");

        // the newborn has finished the first three quests, reached level 3 and holds the reward item
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut eden, "QS174")), "QS174;0;0|333|1741,1;1742,1;1743,1;1744,1|||3573");
        let hero = realm.characters.named("Eden").expect("Eden");
        assert!(hero.xp >= Some(620), "the newborn's XP is at least the sum of the three quest rewards: {:?}", hero.xp);
        assert!(hero.level >= 3, "the newborn reaches level 3: {}", hero.level);
        let bag: Vec<(u32, u32)> = realm.inventories.of("Eden").iter().map(|i| (i.model, i.quantity)).collect();
        assert_eq!(bag, vec![(8536, 1)], "the reward item 8536 is in the bag");

        // quest 179: with 174 finished, the newborn reaches the fourth link — the three guards and 855 stand on
        // 10307, where the newborn is. 855 (the fourth NPC in file order) starts the quest (question 3636, answer
        // 3208); each guard answers with a speech and no answers, and talking marks its objective (spec 31 §3, §14;
        // spec 41 §26)
        realm.npcs = Npcs::parse(&format!(
            "{other}:250:2:860:7101:100:1:-1:-1:-1:,,,,:-1\n\
             {other}:251:2:861:7102:100:1:-1:-1:-1:,,,,:-1\n\
             {other}:252:2:862:7103:100:1:-1:-1:-1:,,,,:-1\n\
             {other}:253:2:855:7104:100:1:-1:-1:-1:,,,,:-1\n"
        ))
        .unwrap();
        realm.dialogs = Dialogs::parse(
            "N860:9001\nN861:9002\nN862:9003\nN855:3636\n\
             Q9001::\nQ9002::\nQ9003::\nQ3636::3208\nR3208:M179\n",
        )
        .unwrap();

        // the accept answer at 855 starts 179 on its first step
        realm.handle(&mut eden, "DC-4");
        assert_eq!(
            realm.handle(&mut eden, "DR3636|3208").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("179".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut eden, "QS179")), "QS179;0;0|345|1791,0;1792,0;1793,0;1794,0|||3636");

        // each guard marks its talk objective; the dialog has no answer, so the newborn leaves it (DV)
        let ask = |question| ServerMessage::DialogQuestion { question, params: vec![], answers: vec![] };
        let notice = ServerMessage::Info { code: "055".into(), params: Some("179".into()) };
        assert_eq!(
            realm.handle(&mut eden, "DC-1").messages,
            vec![ServerMessage::DialogStarted(-1), ask(9001), notice.clone()]
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS179")), "QS179;0;0|345|1791,1;1792,0;1793,0;1794,0|||3636");
        realm.handle(&mut eden, "DV");
        assert_eq!(
            realm.handle(&mut eden, "DC-2").messages,
            vec![ServerMessage::DialogStarted(-2), ask(9002), notice.clone()]
        );
        realm.handle(&mut eden, "DV");
        assert_eq!(realm.handle(&mut eden, "DC-3").messages, vec![ServerMessage::DialogStarted(-3), ask(9003), notice]);
        realm.handle(&mut eden, "DV");

        // back to 855: the last talk objective completes the step, finishes 179 and pays 230 XP
        let xp_179 = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let paid = realm.handle(&mut eden, "DC-4").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("179".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("179".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("230".into()) }).is_some(), "{paid:?}");
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0");
        assert_eq!(wrote(&realm.handle(&mut eden, "QS179")), "QS179;0;0|345|1791,1;1792,1;1793,1;1794,1|||3636");
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.xp, Some(xp_179 + 230), "the newborn's 230 XP of the 179 reward is added");
        assert!(hero.level >= 3, "the newborn is still at least level 3: {}", hero.level);

        // quest 180: with 179 finished, the newborn reaches the fifth link — 180 requires 179 and is accepted at
        // 855 (question 3637, answer 3240), where the newborn stands on 10307. The three people to visit (858,
        // 859, 848) answer with a speech and no answers; talking marks each objective, and back at 855 the last
        // objective completes the step, finishes 180 and pays 150 XP + item 8535 (spec 31 §3, §16; spec 41 §26)
        // close the 855 dialog left open by 179 before starting 180 at the same NPC
        realm.handle(&mut eden, "DV");
        realm.items = ItemTable::parse("384:10:1:1:0::\n8536:10:1:1:0::\n8535:10:1:1:0::\n").unwrap();
        realm.npcs = Npcs::parse(&format!(
            "{other}:250:2:858:7101:100:1:-1:-1:-1:,,,,:-1\n\
             {other}:251:2:859:7102:100:1:-1:-1:-1:,,,,:-1\n\
             {other}:252:2:848:7103:100:1:-1:-1:-1:,,,,:-1\n\
             {other}:253:2:855:7104:100:1:-1:-1:-1:,,,,:-1\n"
        ))
        .unwrap();
        realm.dialogs = Dialogs::parse(
            "N858:9001\nN859:9002\nN848:9003\nN855:3637\n\
             Q9001::\nQ9002::\nQ9003::\nQ3637::3240\nR3240:M180\n",
        )
        .unwrap();

        // the accept answer at 855 starts 180 on its first step
        realm.handle(&mut eden, "DC-4");
        assert_eq!(
            realm.handle(&mut eden, "DR3637|3240").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("180".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut eden, "QS180")), "QS180;0;0|347|1801,0;1802,0;1803,0;1804,0|||3637");

        // each visited person marks its talk objective; the dialog has no answer, so the newborn leaves it (DV)
        let ask = |question| ServerMessage::DialogQuestion { question, params: vec![], answers: vec![] };
        let notice = ServerMessage::Info { code: "055".into(), params: Some("180".into()) };
        assert_eq!(
            realm.handle(&mut eden, "DC-1").messages,
            vec![ServerMessage::DialogStarted(-1), ask(9001), notice.clone()]
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS180")), "QS180;0;0|347|1801,1;1802,0;1803,0;1804,0|||3637");
        realm.handle(&mut eden, "DV");
        assert_eq!(
            realm.handle(&mut eden, "DC-2").messages,
            vec![ServerMessage::DialogStarted(-2), ask(9002), notice.clone()]
        );
        realm.handle(&mut eden, "DV");
        assert_eq!(realm.handle(&mut eden, "DC-3").messages, vec![ServerMessage::DialogStarted(-3), ask(9003), notice]);
        realm.handle(&mut eden, "DV");

        // back to 855: the last talk objective completes the step, finishes 180 and pays 150 XP + item 8535
        let xp_180 = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let paid = realm.handle(&mut eden, "DC-4").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("180".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("180".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("150".into()) }).is_some(), "{paid:?}");
        assert!(
            paid.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))),
            "the reward item enters the bag: {paid:?}"
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QL")), "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0");
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.xp, Some(xp_180 + 150), "the newborn's 150 XP of the 180 reward is added");
        let bag: Vec<(u32, u32)> = realm.inventories.of("Eden").iter().map(|i| (i.model, i.quantity)).collect();
        assert!(bag.contains(&(8535, 1)), "the reward item 8535 is in the bag: {bag:?}");

        // quest 181: with 180 finished, the newborn reaches the sixth link — 181 starts at 856 (question 3646,
        // answer 9101), talks to 857, then delivers 1 of 8528 to 858 for 50 XP + 75 kamas (spec 31 §3, §17)
        // close the 855 dialog left open by 180 before starting 181 at another NPC
        realm.handle(&mut eden, "DV");
        realm.items =
            ItemTable::parse("384:10:1:1:0::\n8536:10:1:1:0::\n8535:10:1:1:0::\n8528:10:1:1:0::\n8529:10:1:1:0::\n")
                .unwrap();
        realm.npcs = Npcs::parse(&format!(
            "{other}:250:2:856:7101:100:1:-1:-1:-1:,,,,:-1\n\
             {other}:251:2:857:7102:100:1:-1:-1:-1:,,,,:-1\n\
             {other}:252:2:858:7103:100:1:-1:-1:-1:,,,,:-1\n\
             {other}:253:2:859:7104:100:1:-1:-1:-1:,,,,:-1\n"
        ))
        .unwrap();
        realm.dialogs = Dialogs::parse(
            "N856:3646\nN857:3655\nN858:3656\nN859:3666\n\
             Q3646::9101\nQ3655::\nQ3656::\nQ3666::\nR9101:M181\n",
        )
        .unwrap();

        // the accept answer at 856 starts 181 on its first step
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3646|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("181".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;0;;0;0"
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS181")), "QS181;0;0|343|745,0||342|3646");

        // talking to 857 marks the talk objective; the dialog has no answer, so the newborn leaves it (DV)
        let ask = |question| ServerMessage::DialogQuestion { question, params: vec![], answers: vec![] };
        let xp_181 = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        // the first step pays its 50 XP there and the quest moves on to the delivery step
        let talked = realm.handle(&mut eden, "DC-2").messages;
        assert_eq!(
            talked[..3],
            [
                ServerMessage::DialogStarted(-2),
                ask(3655),
                ServerMessage::Info { code: "055".into(), params: Some("181".into()) },
            ]
        );
        assert!(talked.contains(&ServerMessage::Info { code: "08".into(), params: Some("50".into()) }), "{talked:?}");
        assert_eq!(wrote(&realm.handle(&mut eden, "QS181")), "QS181;0;0|342|744,0|343||3659");
        // the last objective of the step moves it on at once, so the delivery step is already open
        realm.handle(&mut eden, "DV");

        // talking to 858 with the recipe in the bag finishes 181 and pays 50 XP + 75 kamas
        realm.inventories.give("Eden", 8528, 1, "");
        let kamas_181 = realm.characters.named("Eden").expect("Eden").kamas;
        let paid = realm.handle(&mut eden, "DC-3").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("1~8528".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("181".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("181".into()) }).is_some(), "{paid:?}");
        assert!(
            at(&ServerMessage::Info { code: "08".into(), params: Some("50".into()) }).is_none(),
            "the 50 XP was paid at 857: {paid:?}"
        );
        assert!(at(&ServerMessage::Info { code: "045".into(), params: Some("75".into()) }).is_some(), "{paid:?}");
        realm.handle(&mut eden, "DV");
        let bag: Vec<(u32, u32)> = realm.inventories.of("Eden").iter().map(|i| (i.model, i.quantity)).collect();
        assert!(!bag.contains(&(8528, 1)), "the recipe 8528 is taken: {bag:?}");
        assert!(bag.contains(&(8535, 1)) && bag.contains(&(8536, 1)), "the earlier reward items stay: {bag:?}");
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0"
        );
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(
            (hero.xp, hero.kamas),
            (Some(xp_181 + 50), kamas_181 + 75),
            "the 50 XP and 75 kamas of the 181 reward are added"
        );

        // quest 182: with 181 finished, the seventh link unlocks by play — 182 requires 181 and starts on its
        // first step; the newborn delivers 1 of 8529 to 859 (the fourth NPC) for 150 XP (spec 31 §3, §19)
        assert_eq!(realm.quest_books.begin(eden_id, 182), Some(344));
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;0;;0;0"
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS182")), "QS182;0;0|344|746,0|||3666");

        // talking to 859 with the item in the bag finishes 182 and pays 150 XP
        realm.inventories.give("Eden", 8529, 1, "");
        let xp_182 = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let paid = realm.handle(&mut eden, "DC-4").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("1~8529".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("182".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("182".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("150".into()) }).is_some(), "{paid:?}");
        realm.handle(&mut eden, "DV");
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0"
        );
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.xp, Some(xp_182 + 150), "the 150 XP of the 182 reward is added");
        assert!(hero.level >= 3, "the newborn has climbed the first seven quests: {}", hero.level);

        // quest 183: with 182 finished, the newborn reaches the eighth link — 183 requires nothing and is
        // accepted at 868 (question 3706, answer 3248), where the newborn stands on 10307; talking to 868
        // again marks the talk objective, finishes 183 and pays 20 XP (spec 31 §3, §18; spec 41 §26)
        realm.dialogs =
            Dialogs::parse("N868:3706\nQ3706::3248\nQ3707::3250;3249\nR3248:X\nR3249:X\nR3250:X\n").unwrap();
        realm.dialogs.scripts = crate::scripts::Scripts::parse(
            "868|avail:183|0|ask:3706:3248\n868|avail:183|3248|quest:183;ask:3707:3250,3249\n\
             868|open:183|0|ask:3707:3250,3249\n868|open:183|3250|xp:5;obj:183:1831;end\n",
        )
        .unwrap();
        realm.npcs = Npcs::parse(&format!("{other}:250:2:868:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3706|3248").messages,
            vec![
                ServerMessage::Info { code: "054".into(), params: Some("183".into()) },
                ServerMessage::DialogQuestion { question: 3707, params: vec![], answers: vec![3250, 3249] }
            ]
        );
        realm.handle(&mut eden, "DV");
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0|183;0;;0;0"
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS183")), "QS183;0;0|348|1831,0|||3706");

        // talking to 868 again marks the talk objective, finishes 183 and pays 20 XP
        let xp_183 = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        realm.handle(&mut eden, "DC-1");
        let paid = realm.handle(&mut eden, "DR3707|3250").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("183".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("183".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("20".into()) }).is_some(), "{paid:?}");
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0|183;1;;0;0"
        );
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.xp, Some(xp_183 + 25), "the 5 XP of the script and the 20 of the 183 reward are added");
        assert!(hero.level >= 3, "the newborn has climbed the first eight quests: {}", hero.level);

        // quest 184: with 183 finished, the newborn reaches the ninth link — 184 requires nothing and is
        // accepted at 869 (question 3710, answer 3250), where the newborn stands on 10307; talking to 869
        // again with 6 of 289 and 6 of 421 in the bag takes both, marks both objectives, finishes 184 and
        // pays 250 XP + 2 of 6897 + 1 of 8537 (spec 31 §3, §19; spec 41 §26)
        realm.handle(&mut eden, "DV");
        realm.items = ItemTable::parse(
            "384:10:1:1:0::\n8536:10:1:1:0::\n8535:10:1:1:0::\n8528:10:1:1:0::\n8529:10:1:1:0::\n\
             289:10:1:1:0::\n421:10:1:1:0::\n6897:10:1:1:0::\n8537:10:1:1:0::\n",
        )
        .unwrap();
        realm.dialogs = Dialogs::parse("N869:3710\nQ3710::3250\nR3250:M184\n").unwrap();
        realm.npcs = Npcs::parse(&format!("{other}:250:2:869:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3710|3250").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("184".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0|183;1;;0;0|184;0;;0;0"
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS184")), "QS184;0;0|349|1841,0;1842,0|||3710");

        // talking to 869 again with both items in the bag takes the six of each, marks both objectives,
        // finishes 184 and pays 250 XP + 2 of 6897 + 1 of 8537
        realm.inventories.give("Eden", 289, 6, "");
        realm.inventories.give("Eden", 421, 6, "");
        let xp_184 = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let paid = realm.handle(&mut eden, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("6~289".into()) }), "{paid:?}");
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("6~421".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("184".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("184".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("250".into()) }).is_some(), "{paid:?}");
        assert!(
            paid.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))),
            "the reward items enter the bag: {paid:?}"
        );
        realm.handle(&mut eden, "DV");
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0|183;1;;0;0|184;1;;0;0"
        );
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.xp, Some(xp_184 + 250), "the 250 XP of the 184 reward is added");
        let bag: Vec<(u32, u32)> = realm.inventories.of("Eden").iter().map(|i| (i.model, i.quantity)).collect();
        assert!(
            bag.contains(&(6897, 2)) && bag.contains(&(8537, 1)),
            "the reward items 6897 and 8537 are in the bag: {bag:?}"
        );
        assert!(!bag.contains(&(289, 6)) && !bag.contains(&(421, 6)), "the delivered items are taken: {bag:?}");
        assert!(hero.level >= 3, "the newborn has climbed the first nine quests: {}", hero.level);

        // quest 185: with 184 finished, the newborn reaches the tenth link — 185 requires nothing and is
        // accepted at 870 (question 3718, answer 3258), where the newborn stands on 10307; talking to 870
        // again with 4 of 311 in the bag takes them, marks the objective, finishes 185 and pays 75 XP +
        // 25 kamas (spec 31 §3, §19; spec 41 §26)
        realm.handle(&mut eden, "DV");
        realm.items = ItemTable::parse(
            "384:10:1:1:0::\n8536:10:1:1:0::\n8535:10:1:1:0::\n8528:10:1:1:0::\n8529:10:1:1:0::\n\
             289:10:1:1:0::\n421:10:1:1:0::\n6897:10:1:1:0::\n8537:10:1:1:0::\n311:10:1:1:0::\n",
        )
        .unwrap();
        realm.dialogs = Dialogs::parse("N870:3718\nQ3718::3258\nR3258:M185\n").unwrap();
        realm.npcs = Npcs::parse(&format!("{other}:250:2:870:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3718|3258").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("185".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0|183;1;;0;0|184;1;;0;0|185;0;;0;0"
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS185")), "QS185;0;0|350|1851,0|||3718");

        // talking to 870 again with four items in the bag takes them, marks the objective, finishes 185
        // and pays 75 XP + 25 kamas
        realm.inventories.give("Eden", 311, 4, "");
        let xp_185 = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let kamas_185 = realm.characters.named("Eden").expect("Eden").kamas;
        let paid = realm.handle(&mut eden, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(paid.contains(&ServerMessage::Info { code: "022".into(), params: Some("4~311".into()) }), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "055".into(), params: Some("185".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("185".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("75".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "045".into(), params: Some("25".into()) }).is_some(), "{paid:?}");
        realm.handle(&mut eden, "DV");
        let bag: Vec<(u32, u32)> = realm.inventories.of("Eden").iter().map(|i| (i.model, i.quantity)).collect();
        assert!(!bag.contains(&(311, 4)), "the delivered items are taken: {bag:?}");
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0|183;1;;0;0|184;1;;0;0|185;1;;0;0"
        );
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(
            (hero.xp, hero.kamas),
            (Some(xp_185 + 75), kamas_185 + 25),
            "the 75 XP and 25 kamas of the 185 reward are added"
        );
        assert!(hero.level >= 3, "the newborn has climbed the first ten quests: {}", hero.level);

        // quest 188: with 185 finished, the newborn reaches the eleventh and last link — 188 requires nothing
        // and is accepted at 876 (question 3771, answer 9110), where the newborn stands on 10307; it then wins a
        // fight alone against model 999 with one real class cast (no life override) and talks to 876 again,
        // finishing 188 and paying the last 25 XP (spec 31 §3, §18; spec 41 §26)
        realm.handle(&mut eden, "DV");
        realm.items = ItemTable::parse(
            "384:10:1:1:0::\n8536:10:1:1:0::\n8535:10:1:1:0::\n8528:10:1:1:0::\n8529:10:1:1:0::\n\
             289:10:1:1:0::\n421:10:1:1:0::\n6897:10:1:1:0::\n8537:10:1:1:0::\n311:10:1:1:0::\n",
        )
        .unwrap();
        realm.dialogs = Dialogs::parse("N876:3771\nQ3771::9110\nR9110:M188\n").unwrap();
        realm.npcs = Npcs::parse(&format!("{other}:250:2:876:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3771|9110").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("188".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0|183;1;;0;0|184;1;;0;0|185;1;;0;0|188;0;;0;0"
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS188")), "QS188;0;0|358|778,0|||3771");

        // clear the map and place a fixed group with model 999 on a walkable cell, with the life, PA, PM and spells of
        // its real sheet (spec 31 §3, §18, §64, §167; spec 41 §4l, §4m; spec 44 §1): `monstros.txt`
        // `999:1:1219:100:-1:-1:-1:1` (8 fields, so the AI stays 0) and `monstros-fichas.txt`
        // `999:1:1:10:0:0:0:0,0,0,0,0,0,0:` (life 10, 0 PA, 0 PM, no spell). Its AI is blank (0), so the newborn is
        // not hit back while it walks to it and casts the class spell.
        realm.npcs = crate::npcs::Npcs::default();
        let (map_now, cell_now) = realm.place_of(eden_id.0).expect("the newborn stands on the map");
        assert_eq!(map_now, other, "the newborn is on 10307 before the 188 fight");
        // the 174 win left group 0 of this map gone; bring the gone groups back so a fresh one shows (spec 41 §25)
        realm.presence.respawn_due(u64::MAX);
        // a fixed group keeps its explicit cell across generations, so the newborn walks to a chosen free cell
        let cells: Vec<i32> = (0..grid.count() as i32)
            .filter(|c| grid.walkable(*c, false) && realm.maps.exit(other, *c).is_none())
            .collect();
        let adjacent = |a: i32, b: i32| (0..8u8).any(|d| grid.neighbor(a, d, false) == b);
        // the most open cell (most fight-walkable neighbours) not next to the newborn, so the monster stands where the
        // newborn reaches it on foot
        let group_cell = cells
            .into_iter()
            .filter(|c| *c != cell_now && !adjacent(*c, cell_now))
            .max_by_key(|c| (0..8u8).filter(|d| grid.walkable(grid.neighbor(*c, *d, false), true)).count())
            .expect("a walkable cell for the 999 group");
        let table = crate::monsters::Table::parse(
            "999:1:1219:100:-1:-1:-1:1\n",
            &format!("{other}:0:0:0:0::{group_cell}@999,1\n"),
        )
        .unwrap()
        .with_sheets("999:1:1:10:0:0:0:0,0,0,0,0,0,0:\n")
        .unwrap()
        .with_rewards("999:1:0:0:0\n")
        .unwrap();
        // the class 8 spell 143 stays the only spell the newborn needs (spec 41 §4l, §4m)
        realm.spells.table = crate::spells::SpellTable::parse("143:1:4:1:1:1:100,1,2|5,1,-1\n").unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());

        // walk from where the newborn actually stands to the group, start the fight and take a place in it
        let walked = realm.handle(&mut eden, &format!("GA001{}", walk_to(&grid, cell_now, group_cell)));
        let action = walked
            .messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::Movement { action, .. } => Some(*action),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the walk is accepted: {walked:?} (from {cell_now}, group {group_cell})"));
        let fought = realm.handle(&mut eden, &format!("GKK{action}")).messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| {
                panic!("the cells of the team: {fought:?}, walked {walked:?}, from {cell_now}, group {group_cell}")
            });
        let mine = join_places(&places).into_iter().find(|cell| *cell != group_cell).expect("a cell of the team");
        realm.handle(&mut eden, &format!("Gp{mine}"));
        realm.handle(&mut eden, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the class spell
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(999)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut strolled = false;
        let mut won: Vec<ServerMessage> = Vec::new();
        for _ in 0..200 {
            if eden.fight.is_none() {
                break;
            }
            {
                let fight_id = eden.fight.expect("the fight goes on");
                let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
                if life <= 0 {
                    break;
                }
                if grid.distance(mine, foe) != 1 {
                    if let Some(path) = fight_step(&grid, &occupied, mine, foe, mp) {
                        let moved = realm.handle(&mut eden, &format!("GA001{path}")).messages;
                        assert!(
                            moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                            "the newborn walks the fight grid: {moved:?}"
                        );
                        strolled = true;
                    }
                }
            }
            if eden.fight.is_none() {
                break;
            }
            {
                let fight_id = eden.fight.expect("the fight goes on");
                let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
                if grid.distance(mine, foe) == 1 {
                    won = realm.handle(&mut eden, &format!("GA300143;{foe}")).messages;
                    if eden.fight.is_none() {
                        break;
                    }
                    let now = snapshot(&realm, eden.fight.expect("the fight goes on")).3;
                    assert!(now < life, "spell 143 takes life off the sheet's monster: {won:?}");
                }
            }
            if eden.fight.is_some() {
                won = realm.handle(&mut eden, "Gt").messages;
            }
        }
        assert!(strolled, "the newborn reached the monster by walking");
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the class spell wins the 188 fight: {won:?}"
        );
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "055")),
            "defeating 999 alone marks the objective: {won:?}"
        );
        assert!(eden.fight.is_none(), "the fight is over");
        // the fight was the last objective: it finishes 188 and pays the last 25 XP, so the newborn has finished the
        // whole chain
        let at = |message: &ServerMessage| won.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("188".into()) }).is_some(), "{won:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("25".into()) }).is_some(), "{won:?}");
        assert_eq!(wrote(&realm.handle(&mut eden, "QS188")), "QS188;0;0|358|778,1|||3771");
        assert_eq!(
            wrote(&realm.handle(&mut eden, "QL")),
            "QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0|183;1;;0;0|184;1;;0;0|185;1;;0;0|188;1;;0;0"
        );
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.xp, Some(xp_after_fight(&won) + 25), "the 25 XP of the 188 reward are added to the fight's");
        // spec 41 §4n: the level comes from the accumulated experience; with the real table the 2005 XP of the chain sit
        // between the 1500 of level 4 and the 2800 of level 5, so the chain ends at level 4
        assert_eq!(hero.level, 4, "the newborn ends the eleven quests at level 4 (spec 41 §4n)");
        // spec 41 §4m: the sheet's life at most = 50 + 5 per level above 1 = 65 at level 4, and 6 PA (7 from level 100);
        // the stored life is the one left after the first fight, won at level 1 (max 50), and a level-up does not refill it
        let sheet = combat::hero_of(hero, &Default::default());
        assert_eq!(sheet.max_life, 65, "the level-4 maximum life is 65 (spec 41 §4m)");
        assert_eq!(
            sheet.life, 50,
            "the newborn finishes at the life left from its level-1 first fight, 50 (spec 41 §4m)"
        );
        assert_eq!(sheet.ap, 6, "the newborn has 6 PA (spec 41 §4m)");

        // quest 193 (spec 31 §3 row 12, §20): NPC 884 (question 3813, accept answer 3349) starts it; the newborn then
        // wins alone against model 984 by walking to its real sheet (spec 31 §20, the grade-1 lines of the monster,
        // sheet, spell and reward tables) and talks to 884 again for the reward, 55 XP + the key 8545 (spec 50 §2)
        const KEY: u32 = 8545;
        realm.handle(&mut eden, "DV");
        realm.items = ItemTable::parse(&format!("{KEY}:10:1:1:40::\n")).unwrap();
        realm.dialogs = Dialogs::parse("N884:3813\nQ3813::3349\nR3349:M193\n").unwrap();
        realm.npcs = Npcs::parse(&format!("{other}:250:2:884:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3813|3349").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("193".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS193")), "QS193;0;0|365|793,0;794,0|||3815");

        realm.npcs = crate::npcs::Npcs::default();
        let (_, cell_984) = realm.place_of(eden_id.0).expect("the newborn stands on the map");
        realm.presence.respawn_due(u64::MAX);
        let cells: Vec<i32> = (0..grid.count() as i32)
            .filter(|c| grid.walkable(*c, false) && realm.maps.exit(other, *c).is_none())
            .collect();
        let adjacent = |a: i32, b: i32| (0..8u8).any(|d| grid.neighbor(a, d, false) == b);
        let cell_984_group = cells
            .into_iter()
            .filter(|c| *c != cell_984 && !adjacent(*c, cell_984))
            .max_by_key(|c| (0..8u8).filter(|d| grid.walkable(grid.neighbor(*c, *d, false), true)).count())
            .expect("a walkable cell for the 984 group");
        let table = crate::monsters::Table::parse(
            "984:1:1573:100:-1:-1:-1:10\n",
            &format!("{other}:0:0:0:0::{cell_984_group}@984,1\n"),
        )
        .unwrap()
        .with_sheets("984:1:10:80:6:4:35:2,2,-10,-10,2,32,32:202@1,253@1\n")
        .unwrap()
        .with_rewards("984:1:900:50:90\n")
        .unwrap();
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n202:1:4:1:1:1:100,4,9\n253:1:3:1:5:1:112,6,15\n",
        )
        .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let walked = realm.handle(&mut eden, &format!("GA001{}", walk_to(&grid, cell_984, cell_984_group)));
        let action = walked
            .messages
            .iter()
            .find_map(|m| match m {
                ServerMessage::Movement { action, .. } => Some(*action),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the walk to the 984 is accepted: {walked:?}"));
        let fought = realm.handle(&mut eden, &format!("GKK{action}")).messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let mine = join_places(&places).into_iter().find(|cell| *cell != cell_984_group).expect("a cell of the team");
        realm.handle(&mut eden, &format!("Gp{mine}"));
        realm.handle(&mut eden, "GR1");
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(984)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let mut won: Vec<ServerMessage> = Vec::new();
        for _ in 0..400 {
            let Some(fight_id) = eden.fight else { break };
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                if let Some(path) = fight_step(&grid, &occupied, mine, foe, mp) {
                    realm.handle(&mut eden, &format!("GA001{path}"));
                }
            }
            let Some(fight_id) = eden.fight else { break };
            let (mine, _, foe, _, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                won = realm.handle(&mut eden, &format!("GA300143;{foe}")).messages;
                if eden.fight.is_none() {
                    break;
                }
            }
            won = realm.handle(&mut eden, "Gt").messages;
        }
        assert!(
            won.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
            "the class spell wins the 984 fight: {won:?}"
        );
        assert!(eden.fight.is_none(), "the 984 fight is over");
        assert_eq!(wrote(&realm.handle(&mut eden, "QS193")), "QS193;0;0|365|793,1;794,0|||3815");

        // talking to 884 again completes 193: 55 XP and the key 8545 through the reward, no inventory shortcut
        realm.npcs = Npcs::parse(&format!("{other}:250:2:884:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_193 = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let paid = realm.handle(&mut eden, "DC-1").messages;
        assert!(paid.contains(&ServerMessage::Info { code: "056".into(), params: Some("193".into()) }), "{paid:?}");
        assert_eq!(realm.characters.named("Eden").expect("Eden").xp, Some(xp_193 + 55), "the 55 XP of 193 are added");
        let bag: Vec<(u32, u32)> = realm.inventories.of("Eden").iter().map(|i| (i.model, i.quantity)).collect();
        assert!(bag.contains(&(KEY, 1)), "the reward of 193 puts the first dungeon key in the bag: {bag:?}");

        // spec 50 §2: the keeper (NPC 886, question 3828, answer 3358 for key and keychain, room 10360) takes the key and sends the
        // newborn into the first dungeon room
        let room = 10360;
        realm.dialogs = Dialogs::parse("N886:9201\nQ9201::9202\nR9202:P3828\nQ3828:7:9500;9501\n").unwrap();
        realm.dungeons =
            crate::dungeons::Dungeons::parse(&format!("E886:3828:{KEY}:3358:3358:{room}:{land}:1\n")).unwrap();
        realm.handle(&mut eden, "DV");
        realm.npcs = Npcs::parse(&format!("{other}:250:2:886:7104:100:0:-1:-1:-1:,,,,:-1\n")).unwrap();
        let opened = realm.handle(&mut eden, "DC-1").messages;
        assert!(
            opened.iter().any(|m| matches!(
                m,
                ServerMessage::DialogQuestion { question, answers, .. }
                    if *question == 3828 && answers == &vec![3358u32]
            )),
            "the keeper offers the key answer: {opened:?}"
        );
        let entered = realm.handle(&mut eden, "DR3828|3358").messages;
        assert!(
            entered.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == room)),
            "the newborn enters the first dungeon room: {entered:?}"
        );
        assert_eq!(realm.place_of(eden_id.0), Some((room, land)), "the newborn stands inside the first dungeon");
        assert!(realm.inventories.of("Eden").iter().all(|i| i.model != KEY), "the key is spent");
    }

    #[test]
    fn a_quest_that_requires_another_is_refused_until_the_other_is_played_to_the_end() {
        let mut realm = Realm::new("conta:Bow:2:0:1:-1:-1:-1\n");
        // the three guards of 179 and the three people of 180 share 855, the fourth NPC in file order
        // (actor -4), so the same DC-4 reaches it for both quests (spec 31 §3, §14, §16)
        realm.npcs = Npcs::parse(
            "1001:250:2:860:7101:100:1:-1:-1:-1:,,,,:-1\n\
             1001:251:2:861:7102:100:1:-1:-1:-1:,,,,:-1\n\
             1001:252:2:862:7103:100:1:-1:-1:-1:,,,,:-1\n\
             1001:253:2:855:7104:100:1:-1:-1:-1:,,,,:-1\n\
             1001:254:2:858:7105:100:1:-1:-1:-1:,,,,:-1\n\
             1001:255:2:859:7106:100:1:-1:-1:-1:,,,,:-1\n\
             1001:256:2:848:7107:100:1:-1:-1:-1:,,,,:-1\n",
        )
        .unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        let mut bow = enter(&mut realm);

        // 180 requires 179 finished: its accept answer at 855 does nothing while 179 is still open
        realm.dialogs = Dialogs::parse(
            "N858:9001\nN859:9002\nN848:9003\nN855:3637\n\
             Q9001::\nQ9002::\nQ9003::\nQ3637::3240\nR3240:M180\n",
        )
        .unwrap();
        realm.handle(&mut bow, "DC-4");
        assert_eq!(
            realm.handle(&mut bow, "DR3637|3240").messages,
            vec![ServerMessage::DialogEnded],
            "the required quest is not finished"
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+", "no quest started");
        assert!(realm.handle(&mut bow, "QS180").messages.is_empty());

        // 179 is now played to the end at the same NPCs: 855 starts it, the three guards answer with a
        // speech and no answers, and back at 855 the last talk objective finishes it and pays 230 XP
        realm.dialogs = Dialogs::parse(
            "N860:9001\nN861:9002\nN862:9003\nN855:3636\n\
             Q9001::\nQ9002::\nQ9003::\nQ3636::3208\nR3208:M179\n",
        )
        .unwrap();
        realm.handle(&mut bow, "DC-4");
        assert_eq!(
            realm.handle(&mut bow, "DR3636|3208").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("179".into()) }, ServerMessage::DialogEnded]
        );
        realm.handle(&mut bow, "DC-1");
        realm.handle(&mut bow, "DV");
        realm.handle(&mut bow, "DC-2");
        realm.handle(&mut bow, "DV");
        realm.handle(&mut bow, "DC-3");
        realm.handle(&mut bow, "DV");
        let paid = realm.handle(&mut bow, "DC-4").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("179".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("230".into()) }).is_some(), "{paid:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+179;1;;0;0");
        realm.handle(&mut bow, "DV");

        // with 179 finished by play (not by a set), the same accept answer at 855 now starts 180
        realm.dialogs = Dialogs::parse(
            "N858:9001\nN859:9002\nN848:9003\nN855:3637\n\
             Q9001::\nQ9002::\nQ9003::\nQ3637::3240\nR3240:M180\n",
        )
        .unwrap();
        realm.handle(&mut bow, "DC-4");
        assert_eq!(
            realm.handle(&mut bow, "DR3637|3240").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("180".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+179;1;;0;0|180;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS180")), "QS180;0;0|347|1801,0;1802,0;1803,0;1804,0|||3637");
    }

    #[test]
    fn the_newborn_walks_to_the_real_973_and_wins_172_to_level_two() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spell of breed 8 (the test class), as the
        // tables write them (spec 31 §2, §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so
        // its AI stays 0 (it does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn
        // created on the account is born on the Incarnam map and walks the fight grid to the monster — its cell and
        // life are never rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        realm.spells.table = crate::spells::SpellTable::parse(
            "143:1:4:1:1:1:100,1,2|5,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("8:143:1:1\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new character is created on the account and born on the Incarnam start map
        let mut eden = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut eden, &format!("AT{ticket}"));
        let created = realm.handle(&mut eden, &create_line("Eden", 8)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let eden_id = realm.characters.named("Eden").expect("Eden").id;
        realm.handle(&mut eden, &format!("AS{}", eden_id.0));
        realm.handle(&mut eden, "GC1");
        let born = realm.handle(&mut eden, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(eden_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut eden, "DC-1");
        assert_eq!(
            realm.handle(&mut eden, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut eden, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut eden, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut eden, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = eden.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut eden, &format!("Gp{mine}"));
        realm.handle(&mut eden, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Eden").expect("Eden").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if eden.fight.is_none() {
                break;
            }
            let fight_id = eden.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut eden, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = eden.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut eden, &format!("GA300143;{foe}")).messages;
                if eden.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, eden.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 143 takes life off the sheet's monster: {cast:?}");
            }
            if eden.fight.is_some() {
                realm.handle(&mut eden, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(eden.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Eden").expect("Eden").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut eden, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Eden").expect("Eden").xp.unwrap_or(0);
        let paid = realm.handle(&mut eden, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Eden").expect("Eden");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
        // spec 42 §3: each level gained from 1 gives these characteristic and spell points
        let (capital, spells) = crate::formulas::level_points(hero.level - 1);
        assert_eq!((hero.capital, hero.spell_points), (capital, spells), "spec 42 §3");
        let sheet = paid.iter().find_map(|m| match m {
            ServerMessage::Stats(stats) => Some(stats),
            _ => None,
        });
        let sheet = sheet.expect("the sheet after the level");
        assert_eq!(
            (sheet.capital(), sheet.spell_points()),
            (Some(i64::from(capital)), Some(i64::from(spells))),
            "spec 42 §3"
        );
    }

    #[test]
    fn the_breed_one_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 1, as the tables write
        // them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0 (it
        // does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 1 is created
        // on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life are never
        // rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 1 (spec 41 §4l): 3 is the damage spell (5 AP, range 1 to 6, 2 of
        // fire), 6 and 17 are the other two; and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "3:1:5:1:6:1:99,2,6\n6:1:2:0:0:0:265,9,-1\n17:1:3:1:3:0:401,1503,1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("1:3:1:1\n1:6:1:2\n1:17:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-1 character is created on the account and born on the Incarnam start map
        let mut class1 = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut class1, &format!("AT{ticket}"));
        let created = realm.handle(&mut class1, &create_line("Heroa", 1)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let class1_id = realm.characters.named("Heroa").expect("Heroa").id;
        realm.handle(&mut class1, &format!("AS{}", class1_id.0));
        realm.handle(&mut class1, "GC1");
        let born = realm.handle(&mut class1, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(class1_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut class1, "DC-1");
        assert_eq!(
            realm.handle(&mut class1, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut class1, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut class1, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut class1, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = class1.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut class1, &format!("Gp{mine}"));
        realm.handle(&mut class1, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 3
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Heroa").expect("Heroa").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if class1.fight.is_none() {
                break;
            }
            let fight_id = class1.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut class1, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = class1.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut class1, &format!("GA3003;{foe}")).messages;
                if class1.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, class1.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 3 takes life off the sheet's monster: {cast:?}");
            }
            if class1.fight.is_some() {
                realm.handle(&mut class1, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(class1.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Heroa").expect("Heroa").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut class1, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Heroa").expect("Heroa").xp.unwrap_or(0);
        let paid = realm.handle(&mut class1, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Heroa").expect("Heroa");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    #[test]
    fn the_breed_two_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 2, as the tables
        // write them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays
        // 0 (it does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 2 is
        // created on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life
        // are never rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 2 (spec 41 §4l): 21 is the damage spell (5 AP, range 1 to 5, 4 of
        // fire), 34 and 23 are the other two; and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "34:1:5:1:1:1:181,43,1\n21:1:5:1:5:1:99,4,7\n23:1:3:1:4:1:112,3,4|112,3,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:34:1:1\n2:21:1:2\n2:23:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-2 character is created on the account and born on the Incarnam start map
        let mut osa = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut osa, &format!("AT{ticket}"));
        let created = realm.handle(&mut osa, &create_line("Herob", 2)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let osa_id = realm.characters.named("Herob").expect("Herob").id;
        realm.handle(&mut osa, &format!("AS{}", osa_id.0));
        realm.handle(&mut osa, "GC1");
        let born = realm.handle(&mut osa, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(osa_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut osa, "DC-1");
        assert_eq!(
            realm.handle(&mut osa, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut osa, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut osa, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut osa, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = osa.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut osa, &format!("Gp{mine}"));
        realm.handle(&mut osa, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 21
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Herob").expect("Herob").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if osa.fight.is_none() {
                break;
            }
            let fight_id = osa.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut osa, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = osa.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut osa, &format!("GA30021;{foe}")).messages;
                if osa.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, osa.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 21 takes life off the sheet's monster: {cast:?}");
            }
            if osa.fight.is_some() {
                realm.handle(&mut osa, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(osa.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Herob").expect("Herob").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut osa, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Herob").expect("Herob").xp.unwrap_or(0);
        let paid = realm.handle(&mut osa, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Herob").expect("Herob");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    #[test]
    fn the_breed_three_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 3, as the tables write
        // them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0 (it
        // does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 3 is created
        // on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life are never
        // rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 3 (spec 41 §4l): 43 is the damage spell (4 AP, range 1 to 4, 2 of
        // earth), 51 and 41 are the other two; and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "51:1:2:0:8:1:96,1,2\n43:1:4:1:4:1:97,2,5\n41:1:3:1:1:0:181,237,1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("3:51:1:1\n3:43:1:2\n3:41:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-3 character is created on the account and born on the Incarnam start map
        let mut class4 = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut class4, &format!("AT{ticket}"));
        let created = realm.handle(&mut class4, &create_line("Herod", 3)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let class4_id = realm.characters.named("Herod").expect("Herod").id;
        realm.handle(&mut class4, &format!("AS{}", class4_id.0));
        realm.handle(&mut class4, "GC1");
        let born = realm.handle(&mut class4, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(class4_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut class4, "DC-1");
        assert_eq!(
            realm.handle(&mut class4, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut class4, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut class4, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut class4, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = class4.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut class4, &format!("Gp{mine}"));
        realm.handle(&mut class4, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 43
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Herod").expect("Herod").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if class4.fight.is_none() {
                break;
            }
            let fight_id = class4.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut class4, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = class4.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut class4, &format!("GA30043;{foe}")).messages;
                if class4.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, class4.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 43 takes life off the sheet's monster: {cast:?}");
            }
            if class4.fight.is_some() {
                realm.handle(&mut class4, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(class4.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Herod").expect("Herod").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut class4, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Herod").expect("Herod").xp.unwrap_or(0);
        let paid = realm.handle(&mut class4, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Herod").expect("Herod");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    #[test]
    fn the_breed_four_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 4, as the tables
        // write them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays
        // 0 (it does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 4 is
        // created on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life
        // are never rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 4 (spec 41 §4l): 61 is the damage spell (4 AP, range 1 to 3, 2 to
        // 4 of earth), 72 and 65 are the other two; and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "61:1:4:1:3:1:97,2,4\n72:1:2:0:0:1:150,-1,-1|128,1,-1\n65:1:2:1:3:0:400,2007,1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("4:61:1:1\n4:72:1:2\n4:65:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-4 character is created on the account and born on the Incarnam start map
        let mut eca = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut eca, &format!("AT{ticket}"));
        let created = realm.handle(&mut eca, &create_line("Herof", 4)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let eca_id = realm.characters.named("Herof").expect("Herof").id;
        realm.handle(&mut eca, &format!("AS{}", eca_id.0));
        realm.handle(&mut eca, "GC1");
        let born = realm.handle(&mut eca, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(eca_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut eca, "DC-1");
        assert_eq!(
            realm.handle(&mut eca, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut eca, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut eca, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut eca, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = eca.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut eca, &format!("Gp{mine}"));
        realm.handle(&mut eca, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 61
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Herof").expect("Herof").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if eca.fight.is_none() {
                break;
            }
            let fight_id = eca.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut eca, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = eca.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut eca, &format!("GA30061;{foe}")).messages;
                if eca.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, eca.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 61 takes life off the sheet's monster: {cast:?}");
            }
            if eca.fight.is_some() {
                realm.handle(&mut eca, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(eca.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Herof").expect("Herof").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut eca, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Herof").expect("Herof").xp.unwrap_or(0);
        let paid = realm.handle(&mut eca, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Herof").expect("Herof");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    #[test]
    fn the_breed_five_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 5, as the tables write
        // them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0 (it
        // does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 5 is
        // created on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life
        // are never rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 5 (spec 41 §4l): 83 is the damage spell (6 AP, range 1 to 5, 4 to
        // 8 of fire), 82 and 81 are the other two; and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "82:1:2:0:1:1:107,3,-1|666,-1,-1|120,1,-1\n81:1:1:3:4:1:101,1,-1|666,-1,-1|120,1,-1\n83:1:6:1:5:1:99,4,8|666,-1,-1|120,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("5:82:1:1\n5:81:1:2\n5:83:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-5 character is created on the account and born on the Incarnam start map
        let mut class8 = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut class8, &format!("AT{ticket}"));
        let created = realm.handle(&mut class8, &create_line("Heroh", 5)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let class8_id = realm.characters.named("Heroh").expect("Heroh").id;
        realm.handle(&mut class8, &format!("AS{}", class8_id.0));
        realm.handle(&mut class8, "GC1");
        let born = realm.handle(&mut class8, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(class8_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut class8, "DC-1");
        assert_eq!(
            realm.handle(&mut class8, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut class8, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut class8, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut class8, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = class8.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut class8, &format!("Gp{mine}"));
        realm.handle(&mut class8, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 83
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Heroh").expect("Heroh").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if class8.fight.is_none() {
                break;
            }
            let fight_id = class8.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut class8, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = class8.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut class8, &format!("GA30083;{foe}")).messages;
                if class8.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, class8.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 83 takes life off the sheet's monster: {cast:?}");
            }
            if class8.fight.is_some() {
                realm.handle(&mut class8, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(class8.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Heroh").expect("Heroh").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut class8, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Heroh").expect("Heroh").xp.unwrap_or(0);
        let paid = realm.handle(&mut class8, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Heroh").expect("Heroh");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    #[test]
    fn the_breed_six_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 6, as the tables write
        // them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0 (it
        // does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 6 is
        // created on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life
        // are never rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 6 (spec 41 §4l): 102 is the damage spell (3 AP, range 0 to 5, 4 to
        // 11 of earth), 103 and 105 are the other two; and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "102:1:3:0:5:1:97,4,11|108,1,7\n103:1:2:0:1:1:79,2,1\n105:1:2:1:1:1:4,1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("6:102:1:1\n6:103:1:2\n6:105:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-6 character is created on the account and born on the Incarnam start map
        let mut class9 = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut class9, &format!("AT{ticket}"));
        let created = realm.handle(&mut class9, &create_line("Heroi", 6)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let class9_id = realm.characters.named("Heroi").expect("Heroi").id;
        realm.handle(&mut class9, &format!("AS{}", class9_id.0));
        realm.handle(&mut class9, "GC1");
        let born = realm.handle(&mut class9, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(class9_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut class9, "DC-1");
        assert_eq!(
            realm.handle(&mut class9, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut class9, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut class9, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut class9, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = class9.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut class9, &format!("Gp{mine}"));
        realm.handle(&mut class9, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 102
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Heroi").expect("Heroi").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if class9.fight.is_none() {
                break;
            }
            let fight_id = class9.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut class9, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = class9.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut class9, &format!("GA300102;{foe}")).messages;
                if class9.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, class9.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 102 takes life off the sheet's monster: {cast:?}");
            }
            if class9.fight.is_some() {
                realm.handle(&mut class9, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(class9.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Heroi").expect("Heroi").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut class9, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Heroi").expect("Heroi").xp.unwrap_or(0);
        let paid = realm.handle(&mut class9, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Heroi").expect("Heroi");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    #[test]
    fn the_breed_seven_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 7, as the tables write
        // them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0 (it
        // does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 7 is
        // created on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life
        // are never rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 7 (spec 41 §4l): 125 is the damage spell (6 AP, range 1 to 4, 3 to
        // 8 of fire), 128 and 121 are the other two; and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "125:1:6:1:4:1:99,3,8\n128:1:3:1:1:1:5,1,-1\n121:1:6:0:0:0:108,5,11\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("7:125:1:1\n7:128:1:2\n7:121:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-7 character is created on the account and born on the Incarnam start map
        let mut sadi = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut sadi, &format!("AT{ticket}"));
        let created = realm.handle(&mut sadi, &create_line("Heroj", 7)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let sadi_id = realm.characters.named("Heroj").expect("Heroj").id;
        realm.handle(&mut sadi, &format!("AS{}", sadi_id.0));
        realm.handle(&mut sadi, "GC1");
        let born = realm.handle(&mut sadi, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(sadi_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut sadi, "DC-1");
        assert_eq!(
            realm.handle(&mut sadi, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut sadi, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut sadi, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut sadi, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = sadi.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut sadi, &format!("Gp{mine}"));
        realm.handle(&mut sadi, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 125
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Heroj").expect("Heroj").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if sadi.fight.is_none() {
                break;
            }
            let fight_id = sadi.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut sadi, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = sadi.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut sadi, &format!("GA300125;{foe}")).messages;
                if sadi.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, sadi.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 125 takes life off the sheet's monster: {cast:?}");
            }
            if sadi.fight.is_some() {
                realm.handle(&mut sadi, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(sadi.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Heroj").expect("Heroj").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut sadi, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Heroj").expect("Heroj").xp.unwrap_or(0);
        let paid = realm.handle(&mut sadi, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Heroj").expect("Heroj");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    #[test]
    fn the_breed_nine_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 9, as the tables write
        // them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0 (it
        // does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 9 is
        // created on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life
        // are never rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 9 (spec 41 §4l): 161 is the damage spell (4 AP, range 1 to 7, 9 to
        // 11 of fire), 169 and 164 are the other two; and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "161:1:4:1:7:1:99,9,11|320,1,-1\n169:1:4:1:3:1:98,11,14|5,3,-1\n164:1:4:2:5:1:100,2,3\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("9:161:1:1\n9:169:1:2\n9:164:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-9 character is created on the account and born on the Incarnam start map
        let mut class9 = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut class9, &format!("AT{ticket}"));
        let created = realm.handle(&mut class9, &create_line("Heroi", 9)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let class9_id = realm.characters.named("Heroi").expect("Heroi").id;
        realm.handle(&mut class9, &format!("AS{}", class9_id.0));
        realm.handle(&mut class9, "GC1");
        let born = realm.handle(&mut class9, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(class9_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut class9, "DC-1");
        assert_eq!(
            realm.handle(&mut class9, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut class9, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut class9, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut class9, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = class9.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut class9, &format!("Gp{mine}"));
        realm.handle(&mut class9, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 161
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Heroi").expect("Heroi").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if class9.fight.is_none() {
                break;
            }
            let fight_id = class9.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut class9, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = class9.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut class9, &format!("GA300161;{foe}")).messages;
                if class9.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, class9.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 161 takes life off the sheet's monster: {cast:?}");
            }
            if class9.fight.is_some() {
                realm.handle(&mut class9, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(class9.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Heroi").expect("Heroi").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut class9, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Heroi").expect("Heroi").xp.unwrap_or(0);
        let paid = realm.handle(&mut class9, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Heroi").expect("Heroi");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    #[test]
    fn the_breed_ten_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 10, as the tables write
        // them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays 0 (it
        // does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 10 is
        // created on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life
        // are never rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 10 (spec 41 §4l): 183 is the damage spell (5 AP, range 1 to 6, 4 to
        // 6 of earth), 200 and 193 are the other two; and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "183:1:5:1:6:1:97,4,6\n200:1:3:1:2:1:131,1,1\n193:1:6:1:1:0:181,115,1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("10:183:1:1\n10:200:1:2\n10:193:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-10 character is created on the account and born on the Incarnam start map
        let mut sadi = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut sadi, &format!("AT{ticket}"));
        let created = realm.handle(&mut sadi, &create_line("Heroj", 10)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let sadi_id = realm.characters.named("Heroj").expect("Heroj").id;
        realm.handle(&mut sadi, &format!("AS{}", sadi_id.0));
        realm.handle(&mut sadi, "GC1");
        let born = realm.handle(&mut sadi, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(sadi_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut sadi, "DC-1");
        assert_eq!(
            realm.handle(&mut sadi, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut sadi, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut sadi, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut sadi, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = sadi.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut sadi, &format!("Gp{mine}"));
        realm.handle(&mut sadi, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 183
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Heroj").expect("Heroj").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if sadi.fight.is_none() {
                break;
            }
            let fight_id = sadi.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut sadi, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = sadi.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut sadi, &format!("GA300183;{foe}")).messages;
                if sadi.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, sadi.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 183 takes life off the sheet's monster: {cast:?}");
            }
            if sadi.fight.is_some() {
                realm.handle(&mut sadi, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(sadi.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Heroj").expect("Heroj").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut sadi, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Heroj").expect("Heroj").xp.unwrap_or(0);
        let paid = realm.handle(&mut sadi, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Heroj").expect("Heroj");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    #[test]
    fn the_breed_eleven_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 11, as the tables
        // write them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §1). The monster line has eight fields, so its AI stays
        // 0 (it does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 11 is
        // created on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life
        // are never rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 11 (spec 41 §4l): 432 is the damage spell (4 AP, range 1, 5 to
        // 9 of earth), 431 and 434 are the other two; and the monster's own spells 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "432:1:4:1:1:1:97,5,9|268,5,-1\n431:1:3:0:0:0:788,118,60|776,5,-1\n434:1:3:2:9:1:6,2,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("11:432:1:1\n11:431:1:2\n11:434:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-11 character is created on the account and born on the Incarnam start map
        let mut sacri = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut sacri, &format!("AT{ticket}"));
        let created = realm.handle(&mut sacri, &create_line("Herok", 11)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let sacri_id = realm.characters.named("Herok").expect("Herok").id;
        realm.handle(&mut sacri, &format!("AS{}", sacri_id.0));
        realm.handle(&mut sacri, "GC1");
        let born = realm.handle(&mut sacri, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(sacri_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut sacri, "DC-1");
        assert_eq!(
            realm.handle(&mut sacri, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut sacri, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut sacri, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut sacri, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = sacri.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut sacri, &format!("Gp{mine}"));
        realm.handle(&mut sacri, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 432
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Herok").expect("Herok").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if sacri.fight.is_none() {
                break;
            }
            let fight_id = sacri.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut sacri, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = sacri.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut sacri, &format!("GA300432;{foe}")).messages;
                if sacri.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, sacri.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 432 takes life off the sheet's monster: {cast:?}");
            }
            if sacri.fight.is_some() {
                realm.handle(&mut sacri, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(sacri.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Herok").expect("Herok").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut sacri, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Herok").expect("Herok").xp.unwrap_or(0);
        let paid = realm.handle(&mut sacri, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Herok").expect("Herok");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    #[test]
    fn the_breed_twelve_newborn_walks_to_the_real_973_and_wins_172() {
        let (mut realm, grid, from, _group) = group_realm();
        let map = realm.start.0;
        // grade 1 of 973, the class monster of quest 172, and the level-1 spells of breed 12, as the tables
        // write them (spec 31 §3, §52; spec 41 §4l, §4m; spec 44 §91). The monster line has eight fields, so its AI stays
        // 0 (it does nothing on its turn). The map does not fix the group's cell (spec 31 §3, fight data). A newborn of breed 12 is
        // created on the account, born on the Incarnam map and walks the fight grid to the monster — its cell and life
        // are never rewritten (no target.cell, no life override, no number chosen in the test).
        let table = crate::monsters::Table::parse("973:1:1571:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::-1@973,1\n"))
            .unwrap()
            .with_sheets("973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1\n")
            .unwrap()
            .with_rewards("973:1:50:50:70\n")
            .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group =
            realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).map(|g| g.cell).unwrap();
        // the three level-1 starting spells of breed 12 (spec 41 §4l): 687 is the damage spell (5 AP, range 1, 7 to
        // 11 of fire), 692 deals 7 to 11 of earth (6 AP, range 1) and 686 is the other; and the monster's own spells
        // 250 and 259 at level 1
        realm.spells.table = crate::spells::SpellTable::parse(
            "687:1:5:1:1:1:99,7,11\n692:1:6:1:1:1:97,7,11\n686:1:5:0:0:1:169,1,-1|212,5,-1|211,5,-1|213,5,-1|214,5,-1|210,5,-1|149,1,-1|950,-1,-1\n250:1:4:1:2:1:127,1,-1\n259:1:3:1:1:0:100,1,5\n",
        )
        .unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("12:686:1:1\n12:692:1:2\n12:687:1:3\n").unwrap();
        realm.dialogs = Dialogs::parse("N843:3540\nQ3540::9101\nR9101:M172\n").unwrap();
        realm.levels = crate::experience::real_levels_1_to_20();
        for quest in crate::quests::incarnam() {
            realm.quest_books.table_mut().insert(quest).expect("quest");
        }
        // NPC 843 (the class teacher of quest 172) stands on the Incarnam map, actor -1
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();

        // a brand-new breed-12 character is created on the account and born on the Incarnam start map
        let mut panda = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut panda, &format!("AT{ticket}"));
        let created = realm.handle(&mut panda, &create_line("Herol", 12)).messages;
        let [ServerMessage::CreationAccepted, _list] = &created[..] else { panic!("{created:?}") };
        let panda_id = realm.characters.named("Herol").expect("Herol").id;
        realm.handle(&mut panda, &format!("AS{}", panda_id.0));
        realm.handle(&mut panda, "GC1");
        let born = realm.handle(&mut panda, "GI").messages;
        assert!(
            born.iter().any(|m| matches!(m, ServerMessage::MapComplete)),
            "the newborn enters the Incarnam map: {born:?}"
        );
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(panda_id.0 as u64, tx);

        // the accept answer of the class dialogue starts quest 172 on its first step
        realm.handle(&mut panda, "DC-1");
        assert_eq!(
            realm.handle(&mut panda, "DR3540|9101").messages,
            vec![ServerMessage::Info { code: "054".into(), params: Some("172".into()) }, ServerMessage::DialogEnded]
        );
        assert_eq!(wrote(&realm.handle(&mut panda, "QS172")), "QS172;0;0|329|7130,0;713,0|||3548");

        // clear the map for the walk to the group (the NPC would block the path), then start the fight
        realm.npcs = crate::npcs::Npcs::default();
        realm.handle(&mut panda, &format!("GA001{}", walk_to(&grid, from, group)));
        let fought = realm.handle(&mut panda, "GKK1").messages;
        let places = fought
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightPlaces(places) => Some(places.teams[0].clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the cells of the team: {fought:?}"));
        let fight_id = panda.fight.expect("the fight goes on");
        let foe = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(973))
            .map(|f| (f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
            .expect("the monster");
        assert_eq!(foe.1, 15, "the sheet's life, not a number chosen in the test");
        assert_eq!((foe.2, foe.3, foe.4), (4, 2, 0), "4 AP, 2 MP, and no AI field on the monster line");
        assert_eq!(foe.5, vec![(250, 1), (259, 1)], "the two spells of the grade");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe.0)
            .max_by_key(|cell| grid.distance(*cell, foe.0))
            .expect("a cell of the team");
        realm.handle(&mut panda, &format!("Gp{mine}"));
        realm.handle(&mut panda, "GR1");

        // the newborn walks the fight grid to the monster (its cell is never rewritten) and casts the level-1 spell 687
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(973)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, monster.life, occupied)
        };
        let life_before = realm.characters.named("Herol").expect("Herol").life.unwrap_or(i64::MAX);
        let mut walked = false;
        for _ in 0..80 {
            if panda.fight.is_none() {
                break;
            }
            let fight_id = panda.fight.expect("the fight goes on");
            let (mine, mp, foe, life, occupied) = snapshot(&realm, fight_id);
            if life <= 0 {
                break;
            }
            if grid.distance(mine, foe) != 1 {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut panda, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the newborn walks the fight grid: {moved:?}"
                );
                walked = true;
            }
            let fight_id = panda.fight.expect("the fight goes on");
            let (mine, _, foe, life, _) = snapshot(&realm, fight_id);
            if grid.distance(mine, foe) == 1 {
                let cast = realm.handle(&mut panda, &format!("GA300687;{foe}")).messages;
                if panda.fight.is_none() {
                    assert!(
                        cast.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })),
                        "the last cast ends the fight: {cast:?}"
                    );
                    break;
                }
                let now = snapshot(&realm, panda.fight.expect("the fight goes on")).3;
                assert!(now < life, "spell 687 takes life off the sheet's monster: {cast:?}");
            }
            if panda.fight.is_some() {
                realm.handle(&mut panda, "Gt");
            }
        }
        assert!(walked, "the newborn reached the monster by walking");
        assert!(panda.fight.is_none(), "the fight is over");
        let life_after = realm.characters.named("Herol").expect("Herol").life.unwrap_or(i64::MAX);
        assert!(life_after > 0, "the low-level newborn survives ({life_before} -> {life_after})");
        assert_eq!(wrote(&realm.handle(&mut panda, "QS172")), "QS172;0;0|329|7130,1;713,0|||3548");

        // talking to 843 completes the quest and pays the 105 XP: the newborn reaches level 2
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:843:7101:100:1:-1:-1:-1:,,,,:-1\n")).unwrap();
        let xp_before = realm.characters.named("Herol").expect("Herol").xp.unwrap_or(0);
        let paid = realm.handle(&mut panda, "DC-1").messages;
        let at = |message: &ServerMessage| paid.iter().position(|m| m == message);
        assert!(at(&ServerMessage::Info { code: "056".into(), params: Some("172".into()) }).is_some(), "{paid:?}");
        assert!(at(&ServerMessage::Info { code: "08".into(), params: Some("105".into()) }).is_some(), "{paid:?}");
        let hero = realm.characters.named("Herol").expect("Herol");
        assert_eq!(hero.xp, Some(xp_before + 105), "the 105 XP of the reward is added");
        assert!(hero.level >= 2, "the newborn reaches level 2: {}", hero.level);
    }

    fn info<'a>(code: &'a str, params: &'a str) -> impl Fn(&ServerMessage) -> bool + 'a {
        move |m| matches!(m, ServerMessage::Info { code: c, params: Some(p) } if c == code && p == params)
    }

    /// Talking to 7001 starts the `npc` quest and that talk does not mark its talk objective. A generic objective met
    /// by any dialog is listed first and does not take the slot. A second talk marks the objective and does not start
    /// the quest again.
    #[test]
    fn talking_to_7001_starts_the_npc_quest_and_that_talk_does_not_mark_it() {
        let (mut realm, mut bow) = talking();
        realm.dialogs = Dialogs::parse("N7001:9001\nQ9001::9101\nR9101:X\n").unwrap();
        realm
            .quest_books
            .table_mut()
            .insert(lone(6, 60, Objective { id: 600, kind: ObjectiveKind::OnAnyOpen }, Reward::default(), None))
            .expect("quest");
        realm
            .quest_books
            .table_mut()
            .insert(lone(2, 10, Objective { id: 200, kind: ObjectiveKind::Talk(7001) }, Reward::default(), None))
            .expect("quest");
        realm.quest_books.set_openings(QuestOpenings::parse("6:auto\n2:npc:7001\n").expect("starts"));
        let opened = realm.handle(&mut bow, "DC-1").messages;
        assert!(opened.iter().any(|m| matches!(m, ServerMessage::DialogStarted(-1))), "{opened:?}");
        assert!(opened.iter().any(info("054", "2")), "the talk starts quest 2: {opened:?}");
        assert!(opened.iter().all(|m| !info("054", "6")(m)), "quest 6 does not start: {opened:?}");
        assert!(opened.iter().all(|m| !info("055", "2")(m)), "the start talk does not mark quest 2: {opened:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+2;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS2")), "QS2;0;0|10|200,0||");
        assert!(realm.handle(&mut bow, "QS6").messages.is_empty(), "quest 6 is not in the book");
        realm.handle(&mut bow, "DV");
        let again = realm.handle(&mut bow, "DC-1").messages;
        assert!(again.iter().any(info("055", "2")), "a later talk marks the objective: {again:?}");
        assert!(again.iter().all(|m| !info("054", "2")(m)), "the quest does not start again: {again:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS2")), "QS2;0;0|10|200,1||");
    }

    /// One talk starts only the first quest in file order, not the lower id. The next talk starts the other one and
    /// marks the quest that was already open.
    #[test]
    fn one_talk_starts_only_the_first_quest_in_file_order() {
        let (mut realm, mut bow) = talking();
        realm.dialogs = Dialogs::parse("N7001:9001\nQ9001::9101\nR9101:X\n").unwrap();
        for (id, step, talk, later) in [(21, 210, 211, 212), (20, 200, 201, 202)] {
            realm
                .quest_books
                .table_mut()
                .insert(Quest {
                    id,
                    account: false,
                    repeatable: false,
                    order: None,
                    requires: None,
                    steps: vec![Step {
                        id: step,
                        objectives: vec![
                            Objective { id: talk, kind: ObjectiveKind::Talk(7001) },
                            Objective { id: later, kind: ObjectiveKind::Later },
                        ],
                        previous: None,
                        next: None,
                        question: None,
                        reward: Reward::default(),
                    }],
                })
                .expect("quest");
        }
        realm
            .quest_books
            .table_mut()
            .insert(lone(6, 60, Objective { id: 600, kind: ObjectiveKind::OnAnyOpen }, Reward::default(), None))
            .expect("quest");
        realm.quest_books.set_openings(QuestOpenings::parse("6:auto\n21:npc:7001\n20:npc:7001\n").expect("starts"));
        let opened = realm.handle(&mut bow, "DC-1").messages;
        assert!(opened.iter().any(info("054", "21")), "file order starts 21: {opened:?}");
        assert!(opened.iter().all(|m| !info("054", "20")(m) && !info("054", "6")(m)), "{opened:?}");
        assert!(opened.iter().all(|m| !info("055", "21")(m)), "the start talk does not mark 21: {opened:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+21;0;;0;0");
        realm.handle(&mut bow, "DV");
        let again = realm.handle(&mut bow, "DC-1").messages;
        assert!(again.iter().any(info("054", "20")), "the next talk starts 20: {again:?}");
        assert!(again.iter().any(info("055", "21")), "the later talk marks 21: {again:?}");
        assert!(again.iter().all(|m| !info("054", "21")(m)), "{again:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+20;0;;0;0|21;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS21")), "QS21;0;0|210|211,1;212,0||");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS20")), "QS20;0;0|200|201,0;202,0||");
    }

    /// An NPC whose dialog or script already starts a quest starts nothing from the port table.
    #[test]
    fn an_npc_that_already_gives_a_quest_starts_nothing_from_the_table() {
        let (mut realm, mut bow) = talking();
        realm.dialogs = Dialogs::parse("N7001:9001\nQ9001::9101\nR9101:M8\n").unwrap();
        assert!(realm.dialogs.gives_quest(7001));
        realm
            .quest_books
            .table_mut()
            .insert(lone(2, 10, Objective { id: 200, kind: ObjectiveKind::Talk(7001) }, Reward::default(), None))
            .expect("quest");
        realm
            .quest_books
            .table_mut()
            .insert(lone(8, 80, Objective { id: 800, kind: ObjectiveKind::Later }, Reward::default(), None))
            .expect("quest");
        realm.quest_books.set_openings(QuestOpenings::parse("2:npc:7001\n").expect("starts"));
        let opened = realm.handle(&mut bow, "DC-1").messages;
        assert!(opened.iter().any(|m| matches!(m, ServerMessage::DialogStarted(-1))), "{opened:?}");
        assert!(opened.iter().all(|m| !matches!(m, ServerMessage::Info { code, .. } if code == "054")), "{opened:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+");
        realm.handle(&mut bow, "DV");

        realm.dialogs = Dialogs::parse("N7001:9002\nQ9002::\n").unwrap();
        realm.dialogs.scripts = Scripts::parse("7001|-|0|quest:8;ask:9002\n").unwrap();
        assert!(realm.dialogs.gives_quest(7001));
        let scripted = realm.handle(&mut bow, "DC-1").messages;
        assert!(scripted.iter().any(info("054", "8")), "the script starts quest 8: {scripted:?}");
        assert!(scripted.iter().all(|m| !info("054", "2")(m)), "the table does not start quest 2: {scripted:?}");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+8;0;;0;0");
    }

    /// Killing monster 9101 starts the `auto` quest and finishes it only when the first step has that one objective.
    /// A second quest whose first step has two objectives that the same kill meets starts, stays open, and pays nothing.
    /// Killing 9101 does not start the quest that asks for 9102.
    #[test]
    fn killing_9101_starts_the_auto_quest_and_finishes_it_only_for_a_single_objective() {
        let (mut realm, grid, from, _old) = group_realm();
        let map = realm.start.0;
        let spawn = (0..grid.count() as i32)
            .find(|c| {
                *c != from
                    && realm.maps.exit(map, *c).is_none()
                    && find_path(&grid, from, *c, &PathOptions::default()).is_some()
            })
            .expect("a cell the character can walk to");
        let table =
            crate::monsters::Table::parse("9101:1:1:100:-1:-1:-1:1\n", &format!("{map}:0:0:0:0::{spawn}@9101,1\n"))
                .unwrap()
                .with_sheets("9101:1:1:4:6:3:10:0,0,0,0,0,0,0:\n")
                .unwrap();
        realm.monsters = crate::monsters::Monsters::place(&table, &realm.maps, &crate::npcs::Npcs::default());
        let group = realm.monsters.group(map, 0, 0, &realm.maps, &crate::npcs::Npcs::default()).expect("group").cell;
        assert_eq!(group, spawn, "the group stands on the cell the table names");
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,10,10\n").unwrap();
        realm.spells.classes = crate::spells::ClassSpells::parse("2:7:1:1\n").unwrap();
        realm
            .quest_books
            .table_mut()
            .insert(lone(
                3,
                11,
                Objective { id: 300, kind: ObjectiveKind::Defeat { model: 9101, count: 1 } },
                Reward { xp: 7, ..Reward::default() },
                None,
            ))
            .expect("quest");
        realm
            .quest_books
            .table_mut()
            .insert(lone(
                4,
                12,
                Objective { id: 400, kind: ObjectiveKind::Defeat { model: 9102, count: 1 } },
                Reward::default(),
                None,
            ))
            .expect("quest");
        realm
            .quest_books
            .table_mut()
            .insert(Quest {
                id: 5,
                account: false,
                repeatable: false,
                order: None,
                requires: None,
                steps: vec![Step {
                    id: 13,
                    objectives: vec![
                        Objective { id: 500, kind: ObjectiveKind::Defeat { model: 9101, count: 1 } },
                        Objective { id: 501, kind: ObjectiveKind::DefeatAll(&[(9101, 1)]) },
                    ],
                    previous: None,
                    next: None,
                    question: None,
                    reward: Reward { xp: 9, ..Reward::default() },
                }],
            })
            .expect("quest");
        realm.quest_books.set_openings(QuestOpenings::parse("3:auto\n4:auto\n5:auto\n").expect("starts"));
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut bow = log_in(&mut realm, 1);
        realm.handle(&mut bow, "GI");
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
        let foe_cell = realm
            .fights
            .get(fight_id)
            .expect("the fight goes on")
            .fighters
            .iter()
            .find(|f| f.template == Some(9101))
            .map(|f| f.cell)
            .expect("monster 9101");
        let life = realm
            .fights
            .get(fight_id)
            .expect("the fight")
            .fighters
            .iter()
            .find(|f| f.template == Some(9101))
            .expect("monster")
            .life;
        assert_eq!(life, 4, "the sheet's life, not a life chosen in the test");
        let mine = join_places(&places)
            .into_iter()
            .filter(|cell| *cell != foe_cell)
            .max_by_key(|cell| grid.distance(*cell, foe_cell))
            .expect("a cell of the team");
        realm.handle(&mut bow, &format!("Gp{mine}"));
        realm.handle(&mut bow, "GR1");
        let snapshot = |realm: &Realm, fight: FightId| {
            let fight = realm.fights.get(fight).expect("the fight goes on");
            let hero = fight.fighters.iter().find(|f| f.team == 0).expect("the character");
            let monster = fight.fighters.iter().find(|f| f.template == Some(9101)).expect("the monster");
            let occupied: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).filter(|c| *c != hero.cell).collect();
            (hero.cell, hero.mp, monster.cell, occupied)
        };
        let mut ending = Vec::new();
        for _ in 0..30 {
            if bow.fight.is_none() {
                break;
            }
            let fight_id = bow.fight.expect("the fight goes on");
            let (mine, mp, foe, occupied) = snapshot(&realm, fight_id);
            if !(1..=6).contains(&grid.distance(mine, foe)) {
                let path = fight_step(&grid, &occupied, mine, foe, mp)
                    .unwrap_or_else(|| panic!("no fight step from {mine} toward {foe} with {mp} MP"));
                let moved = realm.handle(&mut bow, &format!("GA001{path}")).messages;
                assert!(
                    moved.iter().any(|m| matches!(m, ServerMessage::Movement { .. })),
                    "the character walks the fight grid: {moved:?}"
                );
            }
            if bow.fight.is_none() {
                break;
            }
            let fight_id = bow.fight.expect("the fight goes on");
            let (mine, _, foe, _) = snapshot(&realm, fight_id);
            if (1..=6).contains(&grid.distance(mine, foe)) {
                ending = realm.handle(&mut bow, &format!("GA3007;{foe}")).messages;
                if bow.fight.is_none() {
                    break;
                }
            }
            if bow.fight.is_some() {
                realm.handle(&mut bow, "Gt");
            }
        }
        assert!(bow.fight.is_none(), "the cast killed monster 9101: {ending:?}");
        assert!(ending.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })), "the fight ends: {ending:?}");
        let at = |code: &str, params: &str| {
            ending
                .iter()
                .position(|m| matches!(m, ServerMessage::Info { code: c, params: Some(p) } if c == code && p == params))
        };
        let started = at("054", "3").unwrap_or_else(|| panic!("the kill starts quest 3: {ending:?}"));
        let marked = at("055", "3").unwrap_or_else(|| panic!("the kill marks the objective: {ending:?}"));
        let finished = at("056", "3").unwrap_or_else(|| panic!("the only step ends the quest: {ending:?}"));
        assert!(started < marked && marked < finished, "start, then the objective, then the end");
        assert!(at("054", "5").is_some(), "the kill also starts the two-objective quest: {ending:?}");
        assert!(at("055", "5").is_some(), "the kill marks that quest: {ending:?}");
        assert!(at("056", "5").is_none(), "a step with two objectives does not finish: {ending:?}");
        assert!(at("08", "7").is_some(), "the single-objective step pays its 7 experience: {ending:?}");
        assert!(at("08", "9").is_none(), "the two-objective step pays nothing: {ending:?}");
        assert!(at("054", "4").is_none(), "killing 9101 does not start the quest that asks for 9102");
        assert_eq!(wrote(&realm.handle(&mut bow, "QL")), "QL+3;1;;0;0|5;0;;0;0");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS3")), "QS3;0;0|11|300,1||");
        assert_eq!(wrote(&realm.handle(&mut bow, "QS5")), "QS5;0;0|13|500,1;501,1||");
    }
}
