//! The pet of the character in the session (spec 52 §1): meals (`OM<food>|8`), the wear of a loss and of the entry into
//! the game, and the souls of a won fight. The rules are in `crate::pets`; this part keeps the objects and the packets.

use super::login::{pods_of, sheet, worn_bonus};
use super::*;
use crate::pets::{self, Fate, Outcome, PetState};
use retro_protocol::inventory::slot;

/// The clock of the pets, in milliseconds since the epoch.
pub(super) fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// The time the pets count: the clock of the server (the system time plus what `Clock::advance` moved), so a pet's meal
/// interval passes when the server's time does (spec 50, T234).
pub(super) fn now(world: &World) -> i64 {
    i64::try_from(world.clock_ms).unwrap_or(i64::MAX)
}

/// The pet object worn at the pet position, with its state (made when the object has none yet).
fn worn_pet(world: &mut World, owner: &str, now: i64) -> Option<(CarriedItem, PetState)> {
    let id = world.inventories.worn_at(owner, slot::PET).first().copied()?;
    pet_of(world, owner, id, now)
}

fn pet_of(world: &mut World, owner: &str, id: u32, now: i64) -> Option<(CarriedItem, PetState)> {
    let item = world.inventories.of(owner).into_iter().find(|i| i.id == id)?;
    world.pets.get(item.model)?;
    if world.inventories.pet(id).is_none() {
        world.inventories.set_pet(id, PetState::new(item.model, now));
    }
    let state = world.inventories.pet(id)?.clone();
    Some((item, state))
}

/// Keeps the new state and effects of a pet object and tells the client: the notices, what became of the object (a ghost
/// goes to the bag, a pet that is gone leaves) and the object as it is now.
fn settle(
    world: &mut World,
    owner: &str,
    item: &CarriedItem,
    state: PetState,
    effects: String,
    outcome: &Outcome,
) -> Vec<ServerMessage> {
    let mut out: Vec<ServerMessage> =
        outcome.notices.iter().map(|code| ServerMessage::Info { code: (*code).to_owned(), params: None }).collect();
    world.inventories.set_pet(item.id, state);
    match outcome.fate {
        Fate::Alive => {}
        Fate::Gone => {
            world.inventories.take(owner, item.id, item.quantity);
            out.push(ServerMessage::ItemRemoved(item.id));
            return out;
        }
        Fate::Ghost(model) => {
            world.inventories.set_model(owner, item.id, model);
            if item.position.is_some() {
                world.inventories.set_position(owner, item.id, None);
                out.push(ServerMessage::ItemMoved { id: item.id, position: None });
            }
        }
    }
    if let Some(now) = world.inventories.set_effects(owner, item.id, &effects) {
        out.push(ServerMessage::ItemsChanged(vec![now]));
    }
    out
}

impl Session {
    /// The meal of a pet: `food` is moved to the pet position (spec 52 §1.4). None when it is not a meal (no pet worn, or
    /// the object is a pet): the caller goes on with the move of an object.
    pub(super) fn feed_pet(&mut self, food: &CarriedItem, world: &mut World, now: i64) -> Option<Reply> {
        let cid = self.selected?;
        let owner = world.characters.get(cid)?.name.clone();
        let food_kind = world.items.get(food.model).map_or(0, |m| m.kind);
        if food_kind == pets::PET_KIND {
            return None;
        }
        let worn = world.inventories.worn_at(&owner, slot::PET).first().copied()?;
        let reply = |messages: Vec<ServerMessage>| Some(Reply { messages, close: false });
        let Some((item, mut state)) = pet_of(world, &owner, worn, now) else {
            return reply(Vec::new());
        };
        let template = world.pets.get(item.model)?.clone();
        if template.potion != 0 && template.potion == food.model {
            let Some(effects) = pets::give_potion(&state, &pets::show(&item.effects, &state)) else {
                return reply(Vec::new());
            };
            let outcome = Outcome { notices: vec!["032"], fate: Fate::Alive };
            let out = settle(world, &owner, &item, state, effects, &outcome);
            crate::persist::save(world);
            return reply(out);
        }
        let stat = template.effect_for(food.model, food_kind);
        if food.model != pets::RESTORE_FOOD && stat.is_none() {
            return reply(vec![ServerMessage::Info { code: "153".into(), params: None }]);
        }
        if !template.ages() && food.model != pets::RESTORE_FOOD {
            return reply(Vec::new());
        }
        let mut out = Vec::new();
        match world.inventories.take(&owner, food.id, 1) {
            Some(0) => out.push(ServerMessage::ItemRemoved(food.id)),
            Some(left) => out.push(ServerMessage::ItemQuantity { id: food.id, quantity: left }),
            None => return reply(Vec::new()),
        }
        let (effects, outcome) = if food.model == pets::RESTORE_FOOD {
            let notice = pets::restore_life(&mut state);
            let notices = notice.into_iter().collect();
            (pets::show(&item.effects, &state), Outcome { notices, fate: Fate::Alive })
        } else {
            pets::eat(&template, &mut state, &item.effects, stat.unwrap_or(0), food.model, now)
        };
        out.extend(settle(world, &owner, &item, state, effects, &outcome));
        if let Some(c) = world.characters.get(cid) {
            out.push(pods_of(c, world.items, world.inventories));
            out.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
        }
        crate::persist::save(world);
        reply(out)
    }

    /// The entry into the game (spec 52 §1.8): each pet of the bag that eats items grows older. The objects are changed
    /// at once (the inventory of the character is sent after); the notices wait for the creation of the game.
    pub(super) fn pets_on_login(&mut self, owner: &str, world: &mut World, now: i64) {
        let mut notices = Vec::new();
        for item in world.inventories.of(owner) {
            let Some((_, mut state)) = pet_of(world, owner, item.id, now) else { continue };
            let Some(template) = world.pets.get(item.model).cloned() else { continue };
            if let Some((effects, outcome)) = pets::on_login(&template, &mut state, &item.effects, now) {
                for code in &outcome.notices {
                    notices.push(ServerMessage::Info { code: (*code).to_owned(), params: None });
                }
                world.inventories.set_pet(item.id, state);
                match outcome.fate {
                    Fate::Alive => {}
                    Fate::Gone => {
                        world.inventories.take(owner, item.id, item.quantity);
                        continue;
                    }
                    Fate::Ghost(model) => {
                        world.inventories.set_model(owner, item.id, model);
                        world.inventories.set_position(owner, item.id, None);
                    }
                }
                world.inventories.set_effects(owner, item.id, &effects);
            }
        }
        self.pet_notices = notices;
    }
}

/// The loss of a fight wears the pet worn by `hero` (spec 52 §1.8): the packets for its client.
pub(super) fn pet_loses_fight(world: &mut World, hero: CharacterId, now: i64) -> Vec<ServerMessage> {
    let Some(owner) = world.characters.get(hero).map(|c| c.name.clone()) else { return Vec::new() };
    let Some((item, mut state)) = worn_pet(world, &owner, now) else { return Vec::new() };
    let Some(template) = world.pets.get(item.model).cloned() else { return Vec::new() };
    let (effects, outcome) = pets::lose_fight(&template, &mut state, &item.effects);
    settle(world, &owner, &item, state, effects, &outcome)
}

/// The souls of a won fight go to the pet worn by `hero` when it eats them (spec 52 §1.9).
pub(super) fn pet_eats_souls(
    world: &mut World,
    hero: CharacterId,
    killed: &[(u32, u32)],
    now: i64,
) -> Vec<ServerMessage> {
    let Some(owner) = world.characters.get(hero).map(|c| c.name.clone()) else { return Vec::new() };
    let Some((item, state)) = worn_pet(world, &owner, now) else { return Vec::new() };
    let Some(template) = world.pets.get(item.model).cloned() else { return Vec::new() };
    if !matches!(template.diet, pets::Diet::Souls(_)) {
        return Vec::new();
    }
    let effects = pets::eat_souls(&template, &item.effects, killed);
    if effects == item.effects {
        return Vec::new();
    }
    settle(world, &owner, &item, state, effects, &Outcome { notices: Vec::new(), fate: Fate::Alive })
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;

    /// A pet (7000, type 18, wears at 8, ghost 7001) that eats item type 34 for wisdom, and a food of that type (7100).
    fn realm_with_pet() -> (Realm, u32, u32) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = ItemTable::parse(
            "7000:18:1:1:0:8:\n7001:18:1:1:0:8:\n7100:34:1:1:0::\n7200:34:1:1:0::\n7300:12:1:1:0::\n7239:12:1:1:0::\n",
        )
        .unwrap();
        realm.pets = crate::pets::Pets::parse("7000:3:5,72:7c|34:80:1:7001:7300\n").unwrap();
        let pet = realm.inventories.give("Bow", 7000, 1, "");
        let food = realm.inventories.give("Bow", 7100, 3, "");
        (realm, pet, food)
    }

    fn messages_with(realm: &mut Realm, s: &mut Session, line: &str) -> Vec<ServerMessage> {
        realm.handle(s, line).messages
    }

    #[test]
    fn a_meal_moved_to_the_pet_position_is_eaten_and_the_pet_grows() {
        let (mut realm, pet, food) = realm_with_pet();
        let mut s = enter(&mut realm);
        messages_with(&mut realm, &mut s, &format!("OM{pet}|8"));
        let out = messages_with(&mut realm, &mut s, &format!("OM{food}|8"));
        assert!(out.contains(&ServerMessage::Info { code: "029".into(), params: None }), "{out:?}");
        assert!(out.contains(&ServerMessage::ItemQuantity { id: food, quantity: 2 }));
        let changed = out
            .iter()
            .find_map(|m| match m {
                ServerMessage::ItemsChanged(items) => items.first().cloned(),
                _ => None,
            })
            .expect("the pet is sent again");
        assert_eq!(changed.id, pet);
        assert!(changed.effects.contains("7c#1#0#0#0d0+1"), "{}", changed.effects);
        assert!(changed.effects.contains("327#1bbc##1bbc"), "{}", changed.effects);
        assert!(out.iter().any(|m| matches!(m, ServerMessage::Pods { .. })));
        assert_eq!(realm.inventories.pet(pet).unwrap().corpulence, 1);
        assert_eq!(realm.inventories.of("Bow").iter().find(|i| i.id == pet).unwrap().position, Some(8));
    }

    #[test]
    fn the_meal_interval_runs_on_the_server_clock() {
        // the pet's table line asks 5 hours between meals; the server clock (the one that tests and the party move) passes
        // 6 of them, so the second meal is on time (spec 50, T234): the pet grows again and loses no life
        let (mut realm, pet, food) = realm_with_pet();
        realm.clock_ms = u64::try_from(unix_ms()).unwrap();
        let mut s = enter(&mut realm);
        messages_with(&mut realm, &mut s, &format!("OM{pet}|8"));
        messages_with(&mut realm, &mut s, &format!("OM{food}|8"));
        realm.clock_ms += 6 * 3_600_000;
        let out = messages_with(&mut realm, &mut s, &format!("OM{food}|8"));
        assert!(out.contains(&ServerMessage::Info { code: "032".into(), params: None }), "{out:?}");
        let worn = realm.inventories.of("Bow").into_iter().find(|i| i.id == pet).unwrap();
        assert!(worn.effects.contains("7c#2#0#0#0d0+2"), "{}", worn.effects);
        assert_eq!(realm.inventories.pet(pet).unwrap().life, 10);
    }

    #[test]
    fn a_food_the_pet_does_not_eat_is_refused_and_kept() {
        let (mut realm, pet, _) = realm_with_pet();
        let other = realm.inventories.give("Bow", 7239, 1, "");
        let mut s = enter(&mut realm);
        messages_with(&mut realm, &mut s, &format!("OM{pet}|8"));
        let out = messages_with(&mut realm, &mut s, &format!("OM{other}|8"));
        assert_eq!(out, vec![ServerMessage::Info { code: "153".into(), params: None }]);
        assert_eq!(realm.inventories.of("Bow").iter().filter(|i| i.id == other).count(), 1);
    }

    #[test]
    fn the_potion_item_gives_the_potion_and_is_not_spent() {
        let (mut realm, pet, _) = realm_with_pet();
        let potion = realm.inventories.give("Bow", 7300, 1, "");
        let mut s = enter(&mut realm);
        messages_with(&mut realm, &mut s, &format!("OM{pet}|8"));
        let out = messages_with(&mut realm, &mut s, &format!("OM{potion}|8"));
        assert_eq!(out[0], ServerMessage::Info { code: "032".into(), params: None });
        // the game marks the item only (effect 940); the state's potion stays off, so the potion can be given again
        assert!(!realm.inventories.pet(pet).unwrap().potion);
        let worn = realm.inventories.of("Bow").into_iter().find(|i| i.id == pet).unwrap();
        assert!(worn.effects.contains("3ac#1##1"), "{}", worn.effects);
        assert_eq!(realm.inventories.of("Bow").iter().filter(|i| i.id == potion).count(), 1);
        let again = messages_with(&mut realm, &mut s, &format!("OM{potion}|8"));
        assert_eq!(again[0], ServerMessage::Info { code: "032".into(), params: None });
    }

    #[test]
    fn the_life_food_gives_a_point_back_and_a_food_without_a_worn_pet_is_an_ordinary_move() {
        let (mut realm, pet, food) = realm_with_pet();
        let mut s = enter(&mut realm);
        assert!(messages_with(&mut realm, &mut s, &format!("OM{food}|8")).is_empty(), "no pet worn");
        messages_with(&mut realm, &mut s, &format!("OM{pet}|8"));
        realm.inventories.set_pet(pet, PetState { life: 4, ..PetState::new(7000, unix_ms()) });
        let life = realm.inventories.give("Bow", 2239, 1, "");
        let out = messages_with(&mut realm, &mut s, &format!("OM{life}|8"));
        assert_eq!(realm.inventories.pet(pet).unwrap().life, 5);
        assert!(out.contains(&ServerMessage::ItemRemoved(life)), "{out:?}");
    }

    #[test]
    fn the_entry_into_the_game_ages_a_pet_that_was_not_fed_and_a_dead_one_becomes_its_ghost() {
        let (mut realm, pet, _) = realm_with_pet();
        realm.inventories.set_position("Bow", pet, Some(8));
        realm.clock_ms = u64::try_from(unix_ms()).unwrap();
        let long_ago = unix_ms() - 200 * 3_600_000;
        realm.inventories.set_pet(pet, PetState { life: 1, corpulence: 1, ..PetState::new(7000, long_ago) });
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        let selected = realm.handle(&mut s, "AS1").messages;
        let ghost = realm.inventories.of("Bow").into_iter().find(|i| i.id == pet).unwrap();
        assert_eq!((ghost.model, ghost.position), (7001, None), "the ghost goes to the bag");
        assert_eq!(realm.inventories.pet(pet).unwrap().model, 7000, "the state keeps the living model");
        let ServerMessage::SelectedCharacter(chosen) = &selected[1] else { panic!("{selected:?}") };
        assert!(chosen.inventory.contains("~1b59~"), "the inventory sent has the ghost: {}", chosen.inventory);
        let created = realm.handle(&mut s, "GC1").messages;
        assert!(created.contains(&ServerMessage::Info { code: "154".into(), params: None }), "{created:?}");
    }

    #[test]
    fn a_lost_fight_takes_a_life_point_of_the_worn_pet() {
        let (mut realm, grid, from, group) = group_realm();
        let pet = realm.inventories.give("Bow", 7000, 1, "");
        realm.items = ItemTable::parse("7000:18:1:1:0:8:\n7001:18:1:1:0:8:\n").unwrap();
        realm.pets = crate::pets::Pets::parse("7000:3:5,72:7c|34:80:1:7001:7300\n").unwrap();
        realm.inventories.set_position("Bow", pet, Some(8));
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in(&mut realm, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        let fight = realm.fights.get_mut(s1.fight.expect("the fight goes on")).expect("the fight goes on");
        let me = fight.heroes[0];
        for f in fight.fighters.iter_mut().filter(|f| f.id == me) {
            f.life = 0;
        }
        let ended = realm.handle(&mut s1, "Gt").messages;
        assert_eq!(realm.inventories.pet(pet).unwrap().life, 9);
        let item = realm.inventories.of("Bow").into_iter().find(|i| i.id == pet).unwrap();
        assert!(item.effects.contains("320#9#0#9"), "{}", item.effects);
        assert!(ended.iter().any(|m| matches!(m, ServerMessage::ItemsChanged(_))), "{ended:?}");
    }
}
