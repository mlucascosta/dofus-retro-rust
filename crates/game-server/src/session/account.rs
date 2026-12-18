//! The account packets of the character list (spec 41 §3c): the queue answer (`Af`), the gifts (`Ag`, `AG`), the name
//! draw (`AP`), the revival of a dead character (`AR`), the looks of the mimibiote (`AE`), the token to change character
//! (`HS`) and the two packets the game reads without an answer (`Ai`, `Ak`).

use super::*;
use crate::mimibiotes;
use retro_protocol::server::GiftEntry;
use server_common::random::Random;
use server_common::tickets::{Grant, TicketStore};

pub(super) mod texts {
    pub const GIFT_TITLE: &str = "Um presente para você";
    pub const GIFT_TEXT: &str = "Um presente de boas-vindas para o seu personagem. Bom jogo!";
}

/// How many names the draw tries before it gives the last one to the player.
const NAME_TRIES: u64 = 20;

impl Session {
    /// `Af`: the place in the queue. The game has no queue: the answer is always the first place of one, with the server
    /// number last.
    pub(super) fn queue_position(&self) -> Reply {
        let fields = ["1", "1", "1", "1"].map(str::to_owned).into_iter().chain([self.server.0.to_string()]).collect();
        Reply { messages: vec![ServerMessage::Queue(fields)], close: false }
    }

    /// The `Ag` packet with what waits for the account; None when nothing waits.
    fn gift_list(&self, account: &str, world: &World) -> Option<ServerMessage> {
        let gifts: Vec<GiftEntry> = world
            .presence
            .gifts
            .of(account)
            .iter()
            .filter_map(|g| {
                let model = world.items.get(g.model)?;
                Some(GiftEntry { model: g.model, quantity: g.quantity, effects: model.effects.clone() })
            })
            .collect();
        let first = gifts.first()?.model;
        Some(ServerMessage::Gifts {
            first,
            title: texts::GIFT_TITLE.to_owned(),
            text: texts::GIFT_TEXT.to_owned(),
            gifts,
        })
    }

    /// `Ag<language>`: the gifts of the account, if there are any (nothing is answered otherwise).
    pub(super) fn gifts(&self, account: &str, world: &World) -> Reply {
        Reply { messages: self.gift_list(account, world).into_iter().collect(), close: false }
    }

    /// `AG<model>|<character>`: one gift object goes to the bag of the character, which must be of the account. The
    /// gifts left are sent again, then `AG` closes the answer. A model that is not a gift, a character of another
    /// account or a refusal of the bag leaves the gifts as they are and answers nothing.
    pub(super) fn gift_attribute(
        &mut self,
        account: &str,
        model: u32,
        character: CharacterId,
        world: &mut World,
    ) -> Reply {
        let Some(name) = world.characters.get(character).filter(|c| c.account == account).map(|c| c.name.clone())
        else {
            return Reply::default();
        };
        let Some(perfect) = world.presence.gifts.take_one(account, model) else {
            return Reply::default();
        };
        world.inventories.create(world.items, &name, model, 1, perfect, world.clock_ms);
        crate::persist::save(world);
        crate::persist::save_gifts(world);
        let mut messages: Vec<ServerMessage> = self.gift_list(account, world).into_iter().collect();
        messages.push(ServerMessage::GiftsDone);
        Reply { messages, close: false }
    }

    /// `AP`: a name for a new character, one the server does not know yet when it can find one.
    pub(super) fn random_name(&self, world: &World) -> Reply {
        let mut seed = world.clock_ms ^ u64::from(world.characters.all().count() as u32);
        let mut name = crate::names::compose(seed);
        for _ in 0..NAME_TRIES {
            if world.characters.named(&name).is_none() {
                break;
            }
            seed = seed.wrapping_add(1);
            name = crate::names::compose(seed);
        }
        Reply { messages: vec![ServerMessage::RandomName(name)], close: false }
    }

    /// `AR<id>`: brings a character of the account back at level 1, with its points, spells, kamas, honor and place as a
    /// new character has them (its bag stays). Any character of the account goes back, dead by energy or not (the game
    /// asks nothing of its state). `BN` answers first, as the game does, then the list. A character that is in the
    /// game, or not of the account, only gets the `BN`.
    pub(super) fn revive(&mut self, account: &str, id: CharacterId, world: &mut World) -> Reply {
        let nothing = Reply { messages: vec![ServerMessage::Nothing], close: false };
        let own = world.characters.get(id).is_some_and(|c| c.account == account && !world.presence.is_playing(id));
        if self.selected.is_some() || !own {
            return nothing;
        }
        if let Some(c) = world.characters.get_mut(id) {
            c.level = 1;
            c.xp = Some(0);
            c.kamas = 0;
            c.capital = 0;
            c.spell_points = 0;
            c.vitality = 0;
            c.base_traits = [0; 6];
            c.spell_levels.clear();
            c.energy = crate::energy::MAX_ENERGY;
            c.life = None;
            c.place = None;
            c.save_point = None;
            c.standing = crate::alignment::Standing::default();
        }
        world.places.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
        crate::persist::save(world);
        Reply { messages: vec![ServerMessage::Nothing, self.list(world.characters, account)], close: false }
    }

    /// `HS`: a token the login takes in place of the password when the client comes back to it (`#S`). It works once.
    pub(super) fn switch_token(&self, account: &str, tickets: &mut TicketStore) -> Reply {
        let token =
            tickets.issue(Grant { account: account.to_owned(), server: self.server }, &mut Random::from_entropy());
        Reply { messages: vec![ServerMessage::SwitchToken(token.0)], close: false }
    }

    /// `AEi1|<kept>|<eaten>`: the mimibiote puts the look of `eaten` on `kept`. Both are in the bag, not worn, not
    /// mimibiote hosts already, of the same type, a type that takes a look, and the kept one is not of a lower level.
    /// The eaten object and the mimibiote leave the bag; `Im022` says so for each. Nothing is answered otherwise.
    pub(super) fn mimibiote_associate(&mut self, keep: u32, eat: u32, world: &mut World) -> Reply {
        let Some(name) = self.selected.and_then(|id| world.characters.get(id)).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        if self.fight.is_some() || keep == eat {
            return Reply::default();
        }
        let bag = world.inventories.of(&name);
        let (Some(host), Some(eaten), Some(tool)) = (
            bag.iter().find(|i| i.id == keep),
            bag.iter().find(|i| i.id == eat),
            bag.iter().find(|i| i.model == mimibiotes::MODEL && i.position.is_none()),
        ) else {
            return Reply::default();
        };
        let (Some(host_model), Some(eaten_model)) = (world.items.get(host.model), world.items.get(eaten.model)) else {
            return Reply::default();
        };
        let allowed = host.position.is_none()
            && eaten.position.is_none()
            && !mimibiotes::has_look(&host.effects)
            && !mimibiotes::has_look(&eaten.effects)
            && host_model.level >= eaten_model.level
            && host_model.kind == eaten_model.kind
            && mimibiotes::takes_look(host_model.kind, host_model.weapon.is_some());
        if !allowed {
            return Reply::default();
        }
        let (eaten_item, tool_id) = (eaten.clone(), tool.id);
        let number = world.presence.eaten.keep(eaten_item.model, &eaten_item.effects);
        let dressed = mimibiotes::put_look(&host.effects, number, eaten_item.model);
        let Some(changed) = world.inventories.set_effects(&name, keep, &dressed) else { return Reply::default() };
        let mut messages = vec![ServerMessage::ItemsChanged(vec![changed])];
        for (id, model) in [(eat, eaten_item.model), (tool_id, mimibiotes::MODEL)] {
            let left = world.inventories.take(&name, id, 1);
            messages.push(match left {
                Some(0) | None => ServerMessage::ItemRemoved(id),
                Some(quantity) => ServerMessage::ItemQuantity { id, quantity },
            });
            messages.push(ServerMessage::Info { code: "022".into(), params: Some(format!("1~{model}")) });
        }
        crate::persist::save(world);
        crate::persist::save_eaten(world);
        Reply { messages, close: false }
    }

    /// `AEi0|<object>`: takes the look off the object: the object that gave it and a new mimibiote come to the bag
    /// (`Im021` for each). Nothing is answered for an object without a look.
    pub(super) fn mimibiote_dissociate(&mut self, id: u32, world: &mut World) -> Reply {
        let Some(name) = self.selected.and_then(|id| world.characters.get(id)).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        if self.fight.is_some() {
            return Reply::default();
        }
        let Some(host) = world.inventories.of(&name).into_iter().find(|i| i.id == id) else {
            return Reply::default();
        };
        let Some((number, look_model)) = mimibiotes::look_of(&host.effects) else {
            return Reply::default();
        };
        let given_back = world.presence.eaten.give_back(number);
        let Some(changed) = world.inventories.set_effects(&name, id, &mimibiotes::take_look(&host.effects)) else {
            return Reply::default();
        };
        let mut messages = vec![ServerMessage::ItemsChanged(vec![changed])];
        // the object that gave the look comes back as it was; a number the server forgot gives a new object of the model
        let (model, effects) = given_back.clone().unwrap_or((look_model, String::new()));
        for (model, effects, forgotten) in
            [(model, effects, given_back.is_none()), (mimibiotes::MODEL, String::new(), false)]
        {
            let joined = world.inventories.similar(&name, model, &effects).is_some();
            let new = if forgotten {
                world.inventories.create(world.items, &name, model, 1, false, world.clock_ms)
            } else {
                world.inventories.add(&name, model, 1, &effects)
            };
            if let Some(given) = world.inventories.of(&name).into_iter().find(|i| i.id == new) {
                messages.push(if joined {
                    ServerMessage::ItemQuantity { id: new, quantity: given.quantity }
                } else {
                    ServerMessage::ItemsAdded(vec![given])
                });
            }
            messages.push(ServerMessage::Info { code: "021".into(), params: Some(format!("1~{model}")) });
        }
        crate::persist::save(world);
        crate::persist::save_eaten(world);
        // a worn object that lost its look shows its own again to the map (`Oa`)
        if host.position.is_some() {
            if let Some(character) = self.selected {
                super::login::show_worn(world, character);
            }
        }
        Reply { messages, close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;

    /// A character that has not chosen yet, with the account logged in.
    fn listing(text: &str) -> (Realm, Session) {
        let mut realm = Realm::new(text);
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        (realm, s)
    }

    fn hats() -> ItemTable {
        ItemTable::parse("9101:16:30:1:40::7d#1#2#3#0d0+3\n9102:16:20:1:40::\n9103:17:30:1:40::\n9104:16:30:1:40::\n")
            .unwrap()
    }

    #[test]
    fn af_answers_the_first_place_with_the_server_number() {
        let (mut realm, mut s) = listing("conta:Bow:2:0:5:-1:-1:-1\n");
        assert_eq!(
            realm.handle(&mut s, "Af").messages,
            vec![ServerMessage::Queue(["1", "1", "1", "1", "601"].map(str::to_owned).to_vec())]
        );
        assert_eq!(realm.handle(&mut Session::new(SERVER), "Af"), Reply::default(), "no ticket yet");
    }

    #[test]
    fn identity_and_key_index_are_read_without_an_answer() {
        let (mut realm, mut s) = listing("conta:Bow:2:0:5:-1:-1:-1\n");
        assert_eq!(realm.handle(&mut s, "Aiabc"), Reply::default());
        assert_eq!(realm.handle(&mut s, "Ak1f"), Reply::default());
    }

    #[test]
    fn ag_sends_the_gifts_of_the_account_and_nothing_when_there_are_none() {
        let (mut realm, mut s) = listing("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = hats();
        assert_eq!(realm.handle(&mut s, "Agpt").messages, vec![]);
        realm.presence.gifts.add("conta", 9101, 2, false);
        realm.presence.gifts.add("conta", 9999, 1, false);
        assert_eq!(
            realm.handle(&mut s, "Agpt").messages,
            vec![ServerMessage::Gifts {
                first: 9101,
                title: texts::GIFT_TITLE.into(),
                text: texts::GIFT_TEXT.into(),
                gifts: vec![GiftEntry { model: 9101, quantity: 2, effects: "7d#1#2#3#0d0+3".into() }],
            }],
            "a model the item table does not know is not listed"
        );
    }

    #[test]
    fn a_gift_goes_to_the_bag_one_at_a_time_and_the_rest_is_sent_again() {
        let (mut realm, mut s) = listing("conta:Bow:2:0:5:-1:-1:-1\nouta:Breeze:4:1:1:-1:-1:-1\n");
        realm.items = hats();
        realm.presence.gifts.add("conta", 9101, 2, false);
        let first = realm.handle(&mut s, "AG9101|1").messages;
        assert!(matches!(first[0], ServerMessage::Gifts { .. }), "{first:?}");
        assert_eq!(first[1], ServerMessage::GiftsDone);
        assert_eq!(realm.inventories.of("Bow").len(), 1);
        let last = realm.handle(&mut s, "AG9101|1").messages;
        assert_eq!(last, vec![ServerMessage::GiftsDone], "no gifts left to send again");
        assert_eq!(realm.inventories.of("Bow").iter().map(|i| i.quantity).sum::<u32>(), 2);
    }

    #[test]
    fn a_gift_is_not_given_to_a_character_of_another_account_or_for_a_model_that_is_not_a_gift() {
        let (mut realm, mut s) = listing("conta:Bow:2:0:5:-1:-1:-1\nouta:Breeze:4:1:1:-1:-1:-1\n");
        realm.items = hats();
        realm.presence.gifts.add("conta", 9101, 1, false);
        assert_eq!(realm.handle(&mut s, "AG9101|2"), Reply::default(), "the character of another account");
        assert_eq!(realm.handle(&mut s, "AG9102|1"), Reply::default(), "not a gift");
        assert_eq!(realm.handle(&mut s, "AG9101|99"), Reply::default(), "no such character");
        assert_eq!(realm.presence.gifts.of("conta").len(), 1, "the gift is still there");
        assert!(realm.inventories.of("Bow").is_empty() && realm.inventories.of("Breeze").is_empty());
    }

    #[test]
    fn a_perfect_gift_keeps_the_best_roll_of_its_stats() {
        let (mut realm, mut s) = listing("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = ItemTable::parse("9101:16:30:1:40::7d#1#a#0#0d0+3\n").unwrap();
        realm.presence.gifts.add("conta", 9101, 1, true);
        realm.handle(&mut s, "AG9101|1");
        assert!(realm.inventories.of("Bow")[0].effects.starts_with("7d#a#"), "{:?}", realm.inventories.of("Bow"));
    }

    #[test]
    fn ap_gives_a_valid_name_that_no_character_has() {
        let (mut realm, mut s) = listing("conta:Bow:2:0:5:-1:-1:-1\n");
        let ServerMessage::RandomName(first) = realm.handle(&mut s, "AP").messages[0].clone() else { panic!() };
        assert!(crate::characters::valid_name(&first), "{first}");
        // the same moment would give the same name: a character that has it makes the draw go on
        realm.characters.create("conta", &first, BreedId(1), Gender::Male, [Color(None); 3]).unwrap();
        let ServerMessage::RandomName(second) = realm.handle(&mut s, "AP").messages[0].clone() else { panic!() };
        assert!(realm.characters.named(&second).is_none(), "{second}");
    }

    #[test]
    fn ar_brings_any_character_of_the_account_back_at_level_one() {
        let (mut realm, mut s) =
            listing("conta:Bow:2:0:5:-1:-1:-1\nconta:Dani:3:0:40:-1:-1:-1\nouta:Breeze:4:1:1:-1:-1:-1\n");
        for id in [1, 3] {
            realm.characters.set_energy(CharacterId(id), crate::energy::DEAD);
        }
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 500;
        let reply = realm.handle(&mut s, "AR1").messages;
        assert_eq!(reply[0], ServerMessage::Nothing);
        assert!(matches!(reply[1], ServerMessage::CharacterList { .. }));
        let bow = realm.characters.get(CharacterId(1)).unwrap();
        assert_eq!((bow.level, bow.kamas, bow.energy), (1, 0, crate::energy::MAX_ENERGY));
        assert_eq!(bow.xp, Some(0));
        // another account (Breeze) or unknown: only the `BN`
        for line in ["AR3", "AR99"] {
            assert_eq!(realm.handle(&mut s, line).messages, vec![ServerMessage::Nothing], "{line}");
        }
        assert_eq!(realm.characters.get(CharacterId(3)).unwrap().energy, crate::energy::DEAD);
        // a living character of the account goes back too
        realm.handle(&mut s, "AR2");
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().level, 1);
    }

    #[test]
    fn hs_gives_a_token_the_login_takes_once_for_the_same_account() {
        let (mut realm, mut s) = listing("conta:Bow:2:0:5:-1:-1:-1\n");
        let ServerMessage::SwitchToken(token) = realm.handle(&mut s, "HS").messages[0].clone() else { panic!() };
        assert_eq!(token.len(), 32);
        assert_eq!(realm.store.take(&token), Some(Grant { account: "conta".into(), server: SERVER }));
        assert_eq!(realm.store.take(&token), None);
        assert_eq!(realm.handle(&mut Session::new(SERVER), "HS"), Reply::default(), "no ticket yet");
    }

    /// Bow in the game with two hats of level 30, a hat of 20, a cape, and the mimibiote.
    fn dressing() -> (Realm, Session, [u32; 5]) {
        let (mut realm, mut s) = listing("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = hats();
        realm.items = ItemTable::parse(
            "9101:16:30:1:40::7d#1#2#3#0d0+3\n9102:16:20:1:40::\n9103:17:30:1:40::\n9104:16:30:1:40::\n4:12:1:1:1::\n",
        )
        .unwrap();
        realm.handle(&mut s, "AS1");
        let ids = [9101, 9102, 9103, 9104, 4].map(|m| realm.inventories.give("Bow", m, 1, ""));
        (realm, s, ids)
    }

    #[test]
    fn a_mimibiote_puts_the_look_of_one_hat_on_another() {
        let (mut realm, mut s, [keep, low, cape, eat, tool]) = dressing();
        let reply = realm.handle(&mut s, &format!("AEi1|{keep}|{eat}")).messages;
        let ServerMessage::ItemsChanged(changed) = &reply[0] else { panic!("{reply:?}") };
        assert!(crate::mimibiotes::has_look(&changed[0].effects));
        assert!(reply.contains(&ServerMessage::ItemRemoved(eat)) && reply.contains(&ServerMessage::ItemRemoved(tool)));
        assert!(reply.contains(&info("022", &format!("1~{}", 9104))) && reply.contains(&info("022", "1~4")));
        let bag = realm.inventories.of("Bow");
        assert!(bag.iter().all(|i| i.id != eat && i.id != tool));
        assert!(bag.iter().any(|i| i.id == low) && bag.iter().any(|i| i.id == cape));
    }

    #[test]
    fn a_mimibiote_refuses_a_lower_level_host_another_type_and_a_second_look() {
        let (mut realm, mut s, [keep, low, cape, eat, _tool]) = dressing();
        assert_eq!(
            realm.handle(&mut s, &format!("AEi1|{low}|{keep}")),
            Reply::default(),
            "the host is of a lower level"
        );
        assert_eq!(realm.handle(&mut s, &format!("AEi1|{keep}|{cape}")), Reply::default(), "another type");
        assert_eq!(realm.handle(&mut s, &format!("AEi1|{keep}|{keep}")), Reply::default(), "the same object");
        assert_eq!(realm.handle(&mut s, &format!("AEi1|{keep}|9999")), Reply::default(), "no such object");
        realm.inventories.set_position("Bow", eat, Some(6));
        assert_eq!(realm.handle(&mut s, &format!("AEi1|{keep}|{eat}")), Reply::default(), "worn");
        realm.inventories.set_position("Bow", eat, None);
        assert!(!realm.handle(&mut s, &format!("AEi1|{keep}|{eat}")).messages.is_empty());
        let tool = realm.inventories.give("Bow", 4, 1, "");
        assert_eq!(
            realm.handle(&mut s, &format!("AEi1|{keep}|{low}")),
            Reply::default(),
            "the host has a look already"
        );
        let _ = tool;
    }

    #[test]
    fn a_mimibiote_needs_the_mimibiote_in_the_bag() {
        let (mut realm, mut s, [keep, _low, _cape, eat, tool]) = dressing();
        realm.inventories.take("Bow", tool, 1);
        assert_eq!(realm.handle(&mut s, &format!("AEi1|{keep}|{eat}")), Reply::default());
    }

    #[test]
    fn taking_the_look_off_gives_back_the_object_and_a_new_mimibiote() {
        let (mut realm, mut s, [keep, _low, _cape, eat, _tool]) = dressing();
        realm.handle(&mut s, &format!("AEi1|{keep}|{eat}"));
        let reply = realm.handle(&mut s, &format!("AEi0|{keep}")).messages;
        let ServerMessage::ItemsChanged(changed) = &reply[0] else { panic!("{reply:?}") };
        assert!(!crate::mimibiotes::has_look(&changed[0].effects));
        assert!(reply.contains(&info("021", "1~9104")) && reply.contains(&info("021", "1~4")));
        let models: Vec<u32> = realm.inventories.of("Bow").iter().map(|i| i.model).collect();
        assert!(models.contains(&9104) && models.contains(&4));
        assert_eq!(realm.handle(&mut s, &format!("AEi0|{keep}")), Reply::default(), "no look left");
    }

    #[test]
    fn the_map_shows_the_model_of_a_worn_object_or_the_look_a_mimibiote_gave_it() {
        let (mut realm, mut s, [keep, _low, _cape, eat, _tool]) = dressing();
        realm.inventories.set_position("Bow", keep, Some(retro_protocol::inventory::slot::HAT));
        let worn = |realm: &Realm| super::super::login::worn_looks("Bow", &realm.inventories);
        assert_eq!(worn(&realm), [None, Some(9101), None, None, None], "its own model");
        // a look given to a worn object needs the object off first; the look is read from its effects
        realm.inventories.set_position("Bow", keep, None);
        realm.handle(&mut s, &format!("AEi1|{keep}|{eat}"));
        realm.inventories.set_position("Bow", keep, Some(retro_protocol::inventory::slot::HAT));
        assert_eq!(worn(&realm), [None, Some(9104), None, None, None], "the look of the object eaten");
        realm.handle(&mut s, &format!("AEi0|{keep}"));
        assert_eq!(worn(&realm), [None, Some(9101), None, None, None], "back to its own after the look came off");
    }

    #[test]
    fn the_gifts_and_the_eaten_objects_survive_a_restart() {
        let (mut realm, mut s, [keep, _, _, eat, _]) = dressing();
        let store = std::sync::Arc::new(store::Store::in_memory().unwrap());
        realm.characters = std::mem::take(&mut realm.characters).attach(store.clone());
        realm.presence.gifts.add("conta", 9101, 2, false);
        realm.handle(&mut s, &format!("AEi1|{keep}|{eat}"));
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.eaten.rows(), realm.presence.eaten.rows());
        assert_eq!(loaded.eaten.rows().len(), 1);
        // the look comes off after the restart: the object that gave it comes back
        realm.presence.eaten = loaded.eaten;
        let back = realm.handle(&mut s, &format!("AEi0|{keep}")).messages;
        assert!(back.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(_))), "{back:?}");
        assert!(crate::persist::testing::reload(&store).eaten.rows().is_empty());
        // gifts: written when one is taken
        realm.handle(&mut s, "AG9101|1");
        let after = crate::persist::testing::reload(&store);
        assert_eq!(after.gifts.of("conta").iter().map(|g| g.quantity).sum::<u32>(), 1);
    }
}
