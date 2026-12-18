//! The numbered actions of the catalog tables (spec 46 §30): what a map does when a fight of a kind ends on it
//! (`acoes-fim-luta.txt`), what an object does when it is used (`acoes-objeto.txt`) and the morphs (`morfos.txt`).
//!
//! Both tables name the actions by the game's numbers; here each number that has an effect becomes a [`Step`], and the
//! steps run for one character. A teleport is not made here: the caller makes it (a fight sends its winners to the place
//! when it ends, an object sends the character through the same map change as the dialogs).

use super::dialog::{give_items, give_kamas, im_message};
use super::*;

/// One effect of an action row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    Teleport { map: u32, cell: i32 },
    SavePoint,
    Kamas(i64),
    Items { model: u32, quantity: i64 },
    StartQuest(u32),
    AdvanceQuest(u32),
    Morph(u32),
    Unmorph,
}

fn number(text: &str) -> Option<i64> {
    text.trim().parse().ok()
}

fn pair(args: &str) -> Option<(i64, i64)> {
    let (a, b) = args.split_once(',')?;
    Some((number(a)?, number(b)?))
}

fn place(args: &str) -> Option<Step> {
    let (map, cell) = pair(args)?;
    Some(Step::Teleport { map: u32::try_from(map).ok()?, cell: i32::try_from(cell).ok()? })
}

fn items(args: &str) -> Option<Step> {
    let (model, quantity) = pair(args)?;
    Some(Step::Items { model: u32::try_from(model).ok()?, quantity })
}

/// The step of a row of `acoes-fim-luta.txt` (the numbers of the game's action list): 0 and 2 teleport (`map,cell`), 4
/// kamas, 5 objects (`model,quantity`), 7 the save point, 24 morph (the number of the morph), 25 back to the own figure,
/// 40 starts a quest and 42 moves a quest on (`quest;step`). Any other number has no effect here.
pub(crate) fn end_step(action: i64, args: &str) -> Option<Step> {
    match action {
        0 | 2 => place(args),
        4 => Some(Step::Kamas(number(args)?)),
        5 => items(args),
        7 => Some(Step::SavePoint),
        24 => Some(Step::Morph(u32::try_from(number(args)?).ok()?)),
        25 => Some(Step::Unmorph),
        40 => Some(Step::StartQuest(u32::try_from(number(args)?).ok()?)),
        42 => Some(Step::AdvanceQuest(u32::try_from(number(args.split(';').next()?)?).ok()?)),
        _ => None,
    }
}

/// The steps of a row of `acoes-objeto.txt`: its types are joined by `;` and its arguments by `|`, one argument for each
/// type (the last one is kept for the types that come after it). 0 teleports (`map,cell`), 1 goes to the save point, 2
/// gives kamas and 26 gives objects (`model,quantity`). Any other type has no effect here.
pub(crate) fn object_steps(kinds: &str, args: &str) -> Vec<Step> {
    let parts: Vec<&str> = args.split('|').collect();
    kinds
        .split(';')
        .enumerate()
        .filter_map(|(turn, kind)| {
            let arg = parts.get(turn).or(parts.last()).copied().unwrap_or("");
            match number(kind)? {
                0 => place(arg),
                1 => Some(Step::SavePoint),
                2 => Some(Step::Kamas(number(arg)?)),
                26 => items(arg),
                _ => None,
            }
        })
        .collect()
}

/// What the steps did: the place the character is to go to (the last teleport) and what it is told.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Done {
    pub place: Option<(u32, i32)>,
    pub messages: Vec<ServerMessage>,
}

/// Runs the `steps` for the character `hero`.
pub(crate) fn run_steps(world: &mut World, hero: CharacterId, steps: &[Step]) -> Done {
    let mut done = Done::default();
    for step in steps {
        match step {
            Step::Teleport { map, cell } => {
                if world.maps.get(*map).is_some() {
                    done.place = Some((*map, *cell));
                }
            }
            Step::SavePoint => {
                let start = world.start_of(hero);
                done.place = world.characters.save_point_or(hero, start).filter(|p| world.maps.get(p.0).is_some());
            }
            Step::Kamas(amount) => done.messages.extend(give_kamas(world, hero, *amount)),
            Step::Items { model, quantity } => done.messages.extend(give_items(world, hero, *model, *quantity)),
            Step::StartQuest(quest) => {
                let level = world.characters.get(hero).map_or(1, |c| c.level);
                if world.quest_books.level_ok(*quest, level) && world.quest_books.begin(hero, *quest).is_some() {
                    done.messages.push(im_message("054", Some(quest.to_string())));
                }
            }
            Step::AdvanceQuest(quest) => {
                world.quest_books.advance(hero, *quest);
            }
            Step::Morph(id) => {
                let gfx = world.presence.catalog.morphs.iter().find(|m| m.id == *id).map(|m| m.gfx);
                if let (Some(gfx), Some(own)) = (gfx, world.characters.get(hero).map(figure)) {
                    world.presence.show_morph(hero, u32::try_from(gfx).ok(), own.0);
                }
            }
            Step::Unmorph => {
                if let Some(own) = world.characters.get(hero).map(figure) {
                    world.presence.show_morph(hero, None, own.0);
                }
            }
        }
    }
    done
}

/// The fight kind of the table (`acoes-fim-luta.txt`, second field) of a finished fight: 0 a duel, 1 an attack between
/// sides, 4 monsters, 5 a collector.
pub(crate) fn fight_kind(fight: &Fight) -> i64 {
    match fight.pvp {
        Some(crate::pvp::PvpKind::Challenge) => 0,
        Some(crate::pvp::PvpKind::Aggression) => 1,
        None if fight.collector.is_some() => 5,
        None => 4,
    }
}

/// The actions the end of a fight of `kind` on `map` runs for the winner `hero`, in the order of the table. A row whose
/// condition does not hold for the character is left out.
pub(crate) fn end_of_fight(world: &mut World, map: u32, kind: i64, hero: CharacterId) -> Done {
    let Some(c) = world.characters.get(hero) else { return Done::default() };
    let facts = facts_of(c, &worn_bonus(c, world.inventories, world.items), world.inventories, world.quest_books);
    let steps: Vec<Step> = world
        .presence
        .catalog
        .end_fights
        .iter()
        .filter(|row| row.map == map && row.fight_type == kind && crate::conditions::holds(&row.cond, &facts))
        .filter_map(|row| end_step(row.action, &row.args))
        .collect();
    run_steps(world, hero, &steps)
}

impl Session {
    /// The object `model` has rows in `acoes-objeto.txt`: they run for the character, the object is spent when one of them
    /// did something, and a teleport changes the map. None when the table has no step for the model.
    pub(super) fn object_action(&mut self, id: u32, model: u32, world: &mut World) -> Option<Reply> {
        let hero = self.selected?;
        let steps: Vec<Step> = world
            .presence
            .catalog
            .object_actions
            .get(&model)?
            .iter()
            .flat_map(|row| object_steps(&row.kind, &row.args))
            .collect();
        if steps.is_empty() {
            return None;
        }
        let owner = world.characters.get(hero)?.name.clone();
        let done = run_steps(world, hero, &steps);
        let left = world.inventories.take(&owner, id, 1)?;
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(id)
        } else {
            ServerMessage::ItemQuantity { id, quantity: left }
        }];
        messages.extend(done.messages);
        if let Some((map, cell)) = done.place {
            messages.extend(self.teleport_messages(map, cell, world));
        }
        crate::persist::save(world);
        Some(Reply { messages, close: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogs::{parse_end_fights, parse_morphs, parse_object_actions};
    use crate::session::test_support::*;

    #[test]
    fn the_numbers_of_the_two_tables_become_steps() {
        assert_eq!(end_step(0, "625,332"), Some(Step::Teleport { map: 625, cell: 332 }));
        assert_eq!(end_step(42, "979;2"), Some(Step::AdvanceQuest(979)));
        assert_eq!(end_step(24, "6"), Some(Step::Morph(6)));
        assert_eq!(end_step(525, "1"), None, "a number with no effect here");
        assert_eq!(
            object_steps("2;26", "300|9101,2"),
            vec![Step::Kamas(300), Step::Items { model: 9101, quantity: 2 }]
        );
        assert_eq!(object_steps("0", "1002,100"), vec![Step::Teleport { map: 1002, cell: 100 }]);
        assert_eq!(object_steps("7", "1"), vec![], "a type with no effect here");
    }

    #[test]
    fn an_object_with_rows_runs_them_is_spent_and_a_teleport_changes_the_map() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = ItemTable::parse("9101:10:1:1:40::\n").unwrap();
        realm.presence.catalog.object_actions =
            parse_object_actions("9201:2;26:300|9101,2\n9202:0:1002,100\n").unwrap();
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let name = realm.characters.get(id).expect("the character").name.clone();
        let gift = realm.inventories.give(&name, 9201, 1, "");
        let said = realm.handle(&mut s, &format!("OU{gift}")).messages;
        assert_eq!(said[0], ServerMessage::ItemRemoved(gift), "the object is spent");
        assert_eq!(realm.characters.get(id).map(|c| c.kamas), Some(300), "the kamas of the row");
        assert!(
            realm.inventories.of(&name).iter().any(|i| i.model == 9101 && i.quantity == 2),
            "the objects of the row"
        );
        let portal = realm.inventories.give(&name, 9202, 1, "");
        let said = realm.handle(&mut s, &format!("OU{portal}")).messages;
        assert_eq!(said[0], ServerMessage::ItemRemoved(portal));
        assert_eq!(realm.place_of(id.0).map(|p| p.0), Some(1002), "the teleport of the row");
        // a model with no row keeps the old way: no life effect, nothing happens
        let plain = realm.inventories.give(&name, 9203, 1, "");
        assert!(realm.handle(&mut s, &format!("OU{plain}")).messages.is_empty());
    }

    #[test]
    fn the_end_of_a_fight_runs_the_rows_of_its_map_and_kind_for_a_winner() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = ItemTable::parse("9101:10:1:1:40::\n").unwrap();
        realm.presence.catalog.end_fights = parse_end_fights(
            "1001:4:0:1002,50:\n1001:4:4:25:\n1001:4:5:9101,3:\n1001:0:4:999:\n1002:4:4:777:\n1001:4:4:5:PL>=100\n",
        )
        .unwrap();
        let s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let mut world = world_of(&mut realm);
        let done = end_of_fight(&mut world, 1001, 4, id);
        assert_eq!(done.place, Some((1002, 50)), "the teleport of the row of a fight against monsters");
        assert_eq!(
            world.characters.get(id).map(|c| c.kamas),
            Some(25),
            "only the rows of that map, that kind, and a condition that holds"
        );
        assert!(world.inventories.of("Bow").iter().any(|i| i.model == 9101 && i.quantity == 3));
        assert_eq!(end_of_fight(&mut world, 1001, 1, id), Done::default(), "no row for a fight of another kind");
    }

    #[test]
    fn a_morph_changes_the_figure_of_the_character_and_it_goes_back() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.presence.catalog.morphs = parse_morphs("6:8035:1541;1;b:0\n").unwrap();
        let s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let mut world = world_of(&mut realm);
        run_steps(&mut world, id, &[Step::Morph(6)]);
        assert_eq!(world.presence.morph_of(id.0), Some(8035));
        run_steps(&mut world, id, &[Step::Morph(7)]);
        assert_eq!(world.presence.morph_of(id.0), Some(8035), "a morph the table does not have changes nothing");
        run_steps(&mut world, id, &[Step::Unmorph]);
        assert_eq!(world.presence.morph_of(id.0), None);
    }
}
