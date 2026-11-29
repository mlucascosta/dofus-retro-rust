//! The magic workshop (spec 48 §8): a rune applied to an item of the window.

use super::jobs::job_experience;
use super::*;
use crate::forgemagic::{self, Kind};

/// Salt of the seed of a forge draw.
const FORGE_SALT: u64 = 0xF6;

/// A draw source: a number in `0..n` from a state that moves on each call (splitmix).
fn draws(seed: u64) -> impl FnMut(u32) -> u32 {
    let mut state = seed;
    move |n| {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z % u64::from(n.max(1))) as u32
    }
}

impl Session {
    /// `EK` in a magic workshop: finds the item, the rune and the potion in the window, and applies the rune. Without an
    /// item of the job, or without a rune and a potion, the window is closed; an item with a negative characteristic, a
    /// rune the table does not know or a potion changes nothing.
    pub(super) fn forge_ready(&mut self, id: CharacterId, owner: &str, window: Crafting, world: &mut World) -> Reply {
        let bag = world.inventories.of(owner);
        let (mut object, mut rune, mut potion) = (None, None, false);
        for (item, quantity) in &window.put {
            let Some(held) = bag.iter().find(|o| o.id == *item) else { continue };
            let kind = world.items.get(held.model).map_or(0, |m| m.kind);
            if object.is_none() && forgemagic::job_takes(window.job, kind) {
                object = Some(held.clone());
            } else if rune.is_none() && kind == forgemagic::RUNE_TYPE {
                rune = Some((held.clone(), *quantity));
            } else if !potion && kind == forgemagic::POTION_TYPE {
                potion = true;
            }
        }
        let Some(object) = object.filter(|_| rune.is_some() || potion) else {
            self.craft = None;
            self.craft_due = None;
            return Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false };
        };
        let Some((rune_item, in_window)) = rune else { return Reply::default() };
        let Some(rune) = world.items.runes().get(rune_item.model) else { return Reply::default() };
        let Some(model) = world.items.get(object.model) else { return Reply::default() };
        let (base, level) = (model.effects.clone(), model.level);
        let effects = if object.effects.is_empty() { base.clone() } else { object.effects.clone() };
        if forgemagic::has_negative(&effects) {
            return Reply::default();
        }
        let well = world.inventories.well(object.id);
        let seed = world.clock_ms ^ (id.0 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ FORGE_SALT;
        let forged = forgemagic::forge(world.items.runes(), &rune, &base, &effects, well, &mut draws(seed));
        let Some(forged) = forged else { return Reply::default() };

        let mut messages = Vec::new();
        let xp = forgemagic::experience(level, rune.weight());
        let job = window.job;
        if forged.kind == Kind::Critical {
            messages.extend(job_experience(world, id.0, job, xp));
        } else if forged.kind == Kind::Neutral {
            // the experience is kept; the game sends no job packet for a neutral result (spec 48 §8)
            world.gathering.jobs.add_xp(world.gather, id.0, job, xp);
        }
        let bag_change = |world: &mut World, item: u32| match world.inventories.take(owner, item, 1) {
            Some(left) if left > 0 => ServerMessage::ItemQuantity { id: item, quantity: left },
            _ => ServerMessage::ItemRemoved(item),
        };
        messages.push(bag_change(world, rune_item.id));
        messages.push(bag_change(world, object.id));
        // An unworn bag item of the same model and the same effect text takes the new one (spec 48 §8). Its well
        // stays; the well of this forge is kept only on an object that did not exist yet.
        let joined = world.inventories.similar(owner, object.model, &forged.effects).map(|item| item.id);
        let new_id = if let Some(id) = joined {
            world.inventories.grow(owner, id, 1);
            id
        } else {
            let id = world.inventories.give(owner, object.model, 1, &forged.effects);
            world.inventories.set_well(id, forged.well);
            id
        };
        if let Some(item) = world.inventories.of(owner).into_iter().find(|i| i.id == new_id) {
            if joined.is_some() {
                messages.push(ServerMessage::ItemQuantity { id: new_id, quantity: item.quantity });
            } else {
                messages.push(ServerMessage::ItemsAdded(vec![item]));
            }
        }
        messages.extend(gather_sheet(world.characters, world.items, id.0, false, &*world.inventories));
        let other = TradeItem {
            add: true,
            item: new_id,
            quantity: 1,
            model: Some(object.model),
            effects: forged.effects.clone(),
        };
        let mine = |item: u32, quantity: u32| ServerMessage::TradeItem {
            mine: true,
            item: TradeItem { add: true, item, quantity, model: None, effects: String::new() },
        };
        let left = in_window.saturating_sub(1);
        if forged.kind == Kind::Critical {
            messages.push(ServerMessage::TradeItem { mine: false, item: other });
            messages.push(ServerMessage::CraftIcon { player: id.0, model: object.model, made: true });
            messages.push(ServerMessage::CraftResult(CraftResult::Made(object.model)));
            messages.push(mine(new_id, 1));
            if left >= 1 {
                messages.push(mine(rune_item.id, left));
            }
        } else {
            let code = if forged.kind == Kind::Neutral { "0194" } else { "0117" };
            messages.push(ServerMessage::Info { code: code.to_owned(), params: None });
            messages.push(ServerMessage::TradeItem { mine: false, item: other });
            messages.push(ServerMessage::CraftIcon { player: id.0, model: object.model, made: false });
            let gone = |item: u32| ServerMessage::TradeItem {
                mine: true,
                item: TradeItem { add: false, item, quantity: 0, model: None, effects: String::new() },
            };
            messages.push(gone(object.id));
            messages.push(mine(new_id, 1));
            messages.push(if left >= 1 { mine(rune_item.id, left) } else { gone(rune_item.id) });
        }
        if let Some(window) = self.craft.as_mut() {
            window.put.clear();
            window.put.insert(new_id, 1);
            if left >= 1 {
                window.put.insert(rune_item.id, left);
            }
        }
        crate::persist::save(world);
        Reply { messages, close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemTable;
    use crate::session::test_support::*;

    /// A dagger (type 5, level 20) with strength 10 to 20, and a strength rune of weight 1.
    const ITEMS: &str =
        "9201:5:20:1:1:1:76#a#14#0#1d11+9\n9301:78:1:1:1::76#1#0#0#0d0+1\n9302:78:1:1:1::7d#1#0#0#0d0+1\n";

    /// Bow knows the dagger-smith job (43) at level 10 and works at the cell 200 with a dagger of strength 15, vitality 3.
    fn smith(clock: u64) -> (Realm, Session, u32, u32) {
        let (mut realm, mut s, _rx) = craftsman();
        realm.items = ItemTable::parse(ITEMS).unwrap().with_runes("9301:1:1\n9302:1:1\n").unwrap();
        realm.gathering.jobs.learn(1, 43, 10, 0);
        realm.clock_ms = clock;
        let dagger = realm.inventories.give("Bow", 9201, 1, "76#f###0d0+15,7d#3###0d0+3");
        let rune = realm.inventories.give("Bow", 9301, 3, "");
        let opened = realm.handle(&mut s, "GA500200;1");
        assert!(matches!(opened.messages.as_slice(), [ServerMessage::CraftStarted { skill: 1, .. }]), "{opened:?}");
        realm.handle(&mut s, &format!("EMO+{dagger}|1"));
        realm.handle(&mut s, &format!("EMO+{rune}|2"));
        (realm, s, dagger, rune)
    }

    #[test]
    fn a_rune_on_a_dagger_uses_one_rune_and_one_item_and_ends_in_the_three_ways() {
        let mut seen = std::collections::HashSet::new();
        for clock in 0..400u64 {
            let (mut realm, mut s, dagger, rune) = smith(clock * 7919);
            let done = realm.craft_after_wait(&mut s).messages;
            let bag = realm.inventories.of("Bow");
            assert!(bag.iter().all(|i| i.id != dagger), "the old dagger is gone");
            assert_eq!(bag.iter().find(|i| i.id == rune).map(|i| i.quantity), Some(2), "one rune used");
            let new = bag.iter().find(|i| i.model == 9201).expect("a new dagger");
            assert_eq!(new.quantity, 1);
            let window = &s.craft.as_ref().unwrap().put;
            assert_eq!(window.get(&new.id), Some(&1));
            assert_eq!(window.get(&rune), Some(&1), "the window keeps what is left of the runes put");
            assert!(done.contains(&ServerMessage::ItemQuantity { id: rune, quantity: 2 }));
            assert!(done.contains(&ServerMessage::ItemRemoved(dagger)));
            let strength = |text: &str| text.split(',').find(|e| e.starts_with("76#")).map(str::to_owned);
            if done.contains(&ServerMessage::CraftResult(CraftResult::Made(9201))) {
                seen.insert("critical");
                assert_eq!(strength(&new.effects).as_deref(), Some("76#10###0d0+16"), "{}", new.effects);
                assert!(new.effects.contains("7d#3###0d0+3"), "a critical success takes nothing: {}", new.effects);
                assert!(done.contains(&ServerMessage::CraftIcon { player: 1, model: 9201, made: true }));
            } else if done.contains(&ServerMessage::Info { code: "0194".into(), params: None }) {
                seen.insert("neutral");
                assert_eq!(strength(&new.effects).as_deref(), Some("76#10###0d0+16"), "{}", new.effects);
                assert!(new.effects.contains("7d#2###0d0+2"), "a point of vitality paid it: {}", new.effects);
                assert!(done.contains(&ServerMessage::CraftIcon { player: 1, model: 9201, made: false }));
            } else {
                seen.insert("failure");
                assert!(done.contains(&ServerMessage::Info { code: "0117".into(), params: None }));
                assert_eq!(strength(&new.effects).as_deref(), Some("76#f###0d0+15"), "{}", new.effects);
                assert!(new.effects.contains("7d#2###0d0+2"), "{}", new.effects);
            }
        }
        assert_eq!(seen.len(), 3, "each result happens: {seen:?}");
    }

    #[test]
    fn a_workshop_without_an_item_or_without_a_rune_is_closed_and_a_negative_item_is_left_alone() {
        let (mut realm, mut s, dagger, rune) = smith(1);
        realm.handle(&mut s, &format!("EMO-{rune}|2"));
        let closed = realm.craft_after_wait(&mut s).messages;
        assert_eq!(closed, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert!(s.craft.is_none());
        assert!(realm.inventories.of("Bow").iter().any(|i| i.id == dagger), "nothing was used");
        // an item with a negative characteristic (here -strength, 0x9d) is not forged
        let (mut realm, mut s, dagger, _rune) = smith(1);
        realm.inventories.set_position("Bow", dagger, None);
        let bad = realm.inventories.give("Bow", 9201, 1, "9d#5###0d0+5");
        realm.handle(&mut s, &format!("EMO-{dagger}|1"));
        realm.handle(&mut s, &format!("EMO+{bad}|1"));
        assert!(realm.craft_after_wait(&mut s).messages.is_empty());
        assert!(realm.inventories.of("Bow").iter().any(|i| i.id == bad));
    }

    #[test]
    fn a_neutral_result_keeps_the_job_experience_and_sends_no_job_packet() {
        let mut seen = std::collections::HashSet::new();
        for clock in 0..400u64 {
            if seen.len() == 3 {
                break;
            }
            let (mut realm, mut s, _dagger, _rune) = smith(clock * 7919);
            let before = job_xp(&realm);
            let done = realm.craft_after_wait(&mut s).messages;
            let after = job_xp(&realm);
            let told = done.iter().any(|m| {
                matches!(
                    m,
                    ServerMessage::JobProgress(_)
                        | ServerMessage::JobLevelUp { .. }
                        | ServerMessage::JobSkills(_)
                        | ServerMessage::JobOptions { .. }
                )
            });
            if done.contains(&ServerMessage::CraftResult(CraftResult::Made(9201))) {
                seen.insert("critical");
                assert!(after > before, "a critical success gives experience");
                assert!(told, "and the job packet goes out");
            } else if done.contains(&ServerMessage::Info { code: "0194".into(), params: None }) {
                seen.insert("neutral");
                assert!(after > before, "a neutral result gives the same experience");
                assert!(!told, "the game sends no job packet for it");
            } else {
                seen.insert("failure");
                assert_eq!(after, before, "a failure gives no experience");
                assert!(!told);
            }
        }
        assert_eq!(seen.len(), 3, "each result happens: {seen:?}");
    }

    fn job_xp(realm: &Realm) -> u64 {
        realm.gathering.jobs.saved(1).into_iter().find(|(job, _)| *job == 43).map(|(_, xp)| xp).unwrap_or(0)
    }

    #[test]
    fn a_critical_success_keeps_the_well_on_the_new_item_and_the_others_set_it_from_the_loss_left() {
        let mut kinds = std::collections::HashMap::new();
        for clock in 0..400u64 {
            let (mut realm, mut s, dagger, _rune) = smith(clock * 7919);
            realm.inventories.set_well(dagger, 5);
            let done = realm.craft_after_wait(&mut s).messages;
            let new = realm.inventories.of("Bow").into_iter().find(|i| i.model == 9201).unwrap();
            let critical = done.contains(&ServerMessage::CraftResult(CraftResult::Made(9201)));
            kinds.insert(critical, realm.inventories.well(new.id));
            assert_eq!(realm.inventories.well(dagger), 5, "the old object keeps its own");
        }
        assert_eq!(kinds.get(&true), Some(&5), "a critical success keeps the well");
        assert_eq!(kinds.get(&false), Some(&0), "the loss was paid by the stats, so nothing is left");
    }

    #[test]
    fn a_forged_item_joins_the_unworn_bag_item_of_the_same_model_and_the_same_effects() {
        // spec 48 §8: the new object stacks with an equal one; the well of the one already there stays
        let mut found = false;
        for clock in 0..400u64 {
            let (mut realm, mut s, _dagger, _rune) = smith(clock * 7919);
            let spare = realm.inventories.give("Bow", 9201, 1, "76#10###0d0+16,7d#3###0d0+3");
            realm.inventories.set_well(spare, 4);
            let done = realm.craft_after_wait(&mut s).messages;
            if !done.contains(&ServerMessage::CraftResult(CraftResult::Made(9201))) {
                continue;
            }
            found = true;
            let daggers: Vec<_> = realm.inventories.of("Bow").into_iter().filter(|i| i.model == 9201).collect();
            assert_eq!(daggers.len(), 1, "the result joined the equal dagger");
            assert_eq!(daggers[0].id, spare);
            assert_eq!(daggers[0].quantity, 2);
            assert_eq!(realm.inventories.well(spare), 4, "the well of the item that was already there stays");
            assert!(done.contains(&ServerMessage::ItemQuantity { id: spare, quantity: 2 }));
            assert!(!done.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))));
            assert_eq!(s.craft.as_ref().unwrap().put.get(&spare), Some(&1));
            break;
        }
        assert!(found, "a critical success happened");
    }
}
