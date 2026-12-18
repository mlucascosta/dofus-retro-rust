//! Objects that are not moved by the trade windows (spec 41 §33): the shortcut bar (`OrA`, `OrM`, `OrR`) and the obvijevans
//! (`Ox` takes one off, `Of` feeds it, `Os` chooses its look). The state is in `crate::shortcuts`; the obvijevan is
//! worked on the effect text of the object (`crate::obvijevans`).

use super::merchant::texts;
use super::*;
use crate::obvijevans;
use crate::shortcuts::Shown;

impl Session {
    /// True when a window is open: the object packets are ignored then (as the game does).
    fn object_busy(&self, world: &World) -> bool {
        self.stand.is_some()
            || self.shop.is_some()
            || self.craft.is_some()
            || self.bank
            || self.stable
            || self.collecting.is_some()
            || self.house.chest.is_some()
            || self.market.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn))
    }

    fn bag_name(&self, world: &World) -> Option<(CharacterId, String)> {
        let id = self.selected?;
        Some((id, world.characters.get(id)?.name.clone()))
    }

    /// `OrA<place>;<object>`: puts an object of the bag on a place of the bar. The same object on another place leaves it
    /// first (`OrR`), then `OrA<place>;<model>;<effects>`. `BN` when the character has no such object.
    pub(super) fn shortcut_add(&mut self, place: u32, item: u32, world: &mut World) -> Reply {
        let Some((id, name)) = self.bag_name(world) else { return Reply::default() };
        let Some(object) = world.inventories.of(&name).into_iter().find(|i| i.id == item) else {
            return Reply { messages: vec![ServerMessage::Nothing], close: false };
        };
        let shown = Shown { model: object.model, effects: object.effects };
        let mut messages = Vec::new();
        if let Some(left) = world.presence.shortcuts.add(id.0, place, shown.clone()) {
            messages.push(ServerMessage::ShortcutRemoved(left));
        }
        messages.push(ServerMessage::ShortcutAdded { place, model: shown.model, effects: shown.effects });
        crate::persist::save_shortcuts(world);
        Reply { messages, close: false }
    }

    /// `OrM<place>;<other place>`: moves a shortcut. `BN` when the first place is empty.
    pub(super) fn shortcut_move(&mut self, from: u32, to: u32, world: &mut World) -> Reply {
        let Some(id) = self.selected else { return Reply::default() };
        let Some((shown, left)) = world.presence.shortcuts.move_to(id.0, from, to) else {
            return Reply { messages: vec![ServerMessage::Nothing], close: false };
        };
        let mut messages: Vec<ServerMessage> = left.map(ServerMessage::ShortcutRemoved).into_iter().collect();
        messages.push(ServerMessage::ShortcutAdded { place: to, model: shown.model, effects: shown.effects });
        crate::persist::save_shortcuts(world);
        Reply { messages, close: false }
    }

    /// `OrR<place>`: frees a place (`OrR`). `BN` when it was empty.
    pub(super) fn shortcut_remove(&mut self, place: u32, world: &mut World) -> Reply {
        let Some(id) = self.selected else { return Reply::default() };
        let message = if world.presence.shortcuts.remove(id.0, place) {
            crate::persist::save_shortcuts(world);
            ServerMessage::ShortcutRemoved(place)
        } else {
            ServerMessage::Nothing
        };
        Reply { messages: vec![message], close: false }
    }

    /// The shortcuts a character gets when it enters the game.
    pub(super) fn shortcut_messages(&self, id: CharacterId, world: &World) -> Vec<ServerMessage> {
        world
            .presence
            .shortcuts
            .of(id.0)
            .into_iter()
            .map(|(place, s)| ServerMessage::ShortcutAdded { place, model: s.model, effects: s.effects })
            .collect()
    }

    /// `Ox<object>|<position>`: takes the obvijevan off the object. The object keeps its own effects and a new obvijevan
    /// (of the model its equipment type gives) comes to the bag with the four effects it kept; the object is sent again
    /// (`OCO`). A notice when the type has no obvijevan or the object has none.
    pub(super) fn obvi_dissociate(&mut self, id: u32, world: &mut World) -> Reply {
        let Some((me, name)) = self.bag_name(world) else { return Reply::default() };
        if self.object_busy(world) {
            return Reply::default();
        }
        let Some(host) = world.inventories.of(&name).into_iter().find(|i| i.id == id) else {
            return Reply::default();
        };
        let notice = |text: &str| Reply { messages: vec![ServerMessage::ServerNotice(text.into())], close: false };
        let Some(model) = world.items.get(host.model).and_then(|m| obvijevans::model_for_type(m.kind)) else {
            return notice(texts::OBVI_TYPE);
        };
        let Some((rest, obvi)) = obvijevans::take_off(&host.effects) else {
            return notice(texts::OBVI_EMPTY);
        };
        let Some(changed) = world.inventories.set_effects(&name, id, &rest) else { return Reply::default() };
        let joined = world.inventories.similar(&name, model, &obvi).is_some();
        let new = world.inventories.add(&name, model, 1, &obvi);
        let Some(given) = world.inventories.of(&name).into_iter().find(|i| i.id == new) else {
            return Reply::default();
        };
        let mut messages = vec![if joined {
            ServerMessage::ItemQuantity { id: new, quantity: given.quantity }
        } else {
            ServerMessage::ItemsAdded(vec![given])
        }];
        messages.push(ServerMessage::ItemsChanged(vec![changed]));
        messages.extend(gather_sheet(world.characters, world.items, me.0, false, world.inventories));
        crate::persist::save(world);
        Reply { messages, close: false }
    }

    /// `Of<object>|<position>|<victim>`: feeds the obvijevan of the object with one of another object of the bag, which
    /// loses one. The object is sent again (`OCO`).
    pub(super) fn obvi_feed(&mut self, id: u32, victim: u32, world: &mut World) -> Reply {
        let Some((me, name)) = self.bag_name(world) else { return Reply::default() };
        if self.object_busy(world) || victim == id {
            return Reply::default();
        }
        let bag = world.inventories.of(&name);
        let (Some(host), Some(eaten)) =
            (bag.iter().find(|i| i.id == id), bag.iter().find(|i| i.id == victim && i.position.is_none()))
        else {
            return Reply::default();
        };
        let level = world.items.get(eaten.model).map_or(0, |m| m.level);
        let Some(fed) = obvijevans::feed(&host.effects, level) else { return Reply::default() };
        let Some(left) = world.inventories.take(&name, victim, 1) else { return Reply::default() };
        let Some(changed) = world.inventories.set_effects(&name, id, &fed) else { return Reply::default() };
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(victim)
        } else {
            ServerMessage::ItemQuantity { id: victim, quantity: left }
        }];
        messages.push(ServerMessage::ItemsChanged(vec![changed]));
        messages.extend(gather_sheet(world.characters, world.items, me.0, false, world.inventories));
        crate::persist::save(world);
        Reply { messages, close: false }
    }

    /// `Os<object>|<position>|<look>`: the obvijevan of the object shows another look (1 to 20). The object is sent again.
    pub(super) fn obvi_skin(&mut self, id: u32, skin: u32, world: &mut World) -> Reply {
        let Some((_, name)) = self.bag_name(world) else { return Reply::default() };
        if self.object_busy(world) {
            return Reply::default();
        }
        let Some(host) = world.inventories.of(&name).into_iter().find(|i| i.id == id) else {
            return Reply::default();
        };
        let Some(effects) = obvijevans::set_skin(&host.effects, skin) else { return Reply::default() };
        let Some(changed) = world.inventories.set_effects(&name, id, &effects) else { return Reply::default() };
        crate::persist::save(world);
        Reply { messages: vec![ServerMessage::ItemsChanged(vec![changed])], close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;

    const HAT_WITH_OBVI: &str = "7d#1#2#3#0d0+3,3ca#0#0#2b,3cb#0#0#1,3cc#0#0#5,3cd#0#0#a,3ce#0#0#a";

    /// Bow with an hat (type 16, level 30) that carries an obvijevan, and a food of level 90.
    fn obvi_realm() -> (Realm, Session, u32, u32) {
        let (mut realm, s) = shop_realm(0);
        realm.items = ItemTable::parse("9101:16:30:1:40::\n9102:12:90:1:100::\n9103:2:1:1:1::\n").unwrap();
        let hat = realm.inventories.give("Bow", 9101, 1, HAT_WITH_OBVI);
        let food = realm.inventories.give("Bow", 9102, 2, "");
        (realm, s, hat, food)
    }

    #[test]
    fn a_shortcut_is_added_moved_and_removed_with_the_game_packets() {
        let (mut realm, mut s) = shop_realm(0);
        let a = realm.inventories.give("Bow", 9101, 1, "7e#1");
        let b = realm.inventories.give("Bow", 9102, 1, "");
        assert_eq!(
            realm.handle(&mut s, &format!("OrA4;{a}")).messages,
            vec![ServerMessage::ShortcutAdded { place: 4, model: 9101, effects: "7e#1".into() }]
        );
        assert_eq!(
            realm.handle(&mut s, &format!("OrA6;{a}")).messages,
            vec![
                ServerMessage::ShortcutRemoved(4),
                ServerMessage::ShortcutAdded { place: 6, model: 9101, effects: "7e#1".into() }
            ],
            "the same object is on one place"
        );
        realm.handle(&mut s, &format!("OrA1;{b}"));
        assert_eq!(
            realm.handle(&mut s, "OrM1;9").messages,
            vec![
                ServerMessage::ShortcutRemoved(1),
                ServerMessage::ShortcutAdded { place: 9, model: 9102, effects: String::new() }
            ]
        );
        assert_eq!(realm.handle(&mut s, "OrR9").messages, vec![ServerMessage::ShortcutRemoved(9)]);
        assert_eq!(realm.handle(&mut s, "OrR9").messages, vec![ServerMessage::Nothing], "already free");
        assert_eq!(realm.handle(&mut s, "OrM1;2").messages, vec![ServerMessage::Nothing], "nothing to move");
        assert_eq!(
            realm.handle(&mut s, "OrA3;9999").messages,
            vec![ServerMessage::Nothing],
            "not the character's object"
        );
    }

    #[test]
    fn the_shortcut_bar_survives_a_restart() {
        let (mut realm, mut s) = shop_realm(0);
        let store = with_store(&mut realm);
        let a = realm.inventories.give("Bow", 9101, 1, "7e#1");
        let b = realm.inventories.give("Bow", 9102, 1, "");
        realm.handle(&mut s, &format!("OrA4;{a}"));
        realm.handle(&mut s, &format!("OrA1;{b}"));
        realm.handle(&mut s, "OrM1;9");
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.shortcuts.of(1), realm.presence.shortcuts.of(1));
        assert_eq!(loaded.shortcuts.of(1).len(), 2);
        realm.handle(&mut s, "OrR4");
        realm.handle(&mut s, "OrR9");
        assert!(crate::persist::testing::reload(&store).shortcuts.of(1).is_empty(), "an emptied bar leaves no row");
    }

    #[test]
    fn the_shortcuts_come_back_when_the_character_enters_the_game() {
        let (mut realm, mut s) = shop_realm(0);
        let a = realm.inventories.give("Bow", 9101, 1, "");
        realm.handle(&mut s, &format!("OrA2;{a}"));
        let world = world_of(&mut realm);
        assert_eq!(
            s.shortcut_messages(CharacterId(1), &world),
            vec![ServerMessage::ShortcutAdded { place: 2, model: 9101, effects: String::new() }]
        );
    }

    #[test]
    fn taking_the_obvijevan_off_gives_it_to_the_bag_with_its_four_effects_and_sends_the_object_again() {
        let (mut realm, mut s, hat, _) = obvi_realm();
        let done = realm.handle(&mut s, &format!("Ox{hat}|-1")).messages;
        let ServerMessage::ItemsAdded(new) = &done[0] else { panic!("{done:?}") };
        assert_eq!(
            (new[0].model, new[0].quantity),
            (9234, 1),
            "the hat is type 16: its obvijevan is the model of that type"
        );
        assert_eq!(new[0].effects, "3cb#0#0#1,3cc#0#0#5,3cd#0#0#a,3ce#0#0#a");
        let ServerMessage::ItemsChanged(changed) = &done[1] else { panic!("{done:?}") };
        assert_eq!(changed[0].id, hat);
        assert_eq!(changed[0].effects, "7d#1#2#3#0d0+3");
    }

    #[test]
    fn an_object_without_obvijevan_or_of_a_type_that_has_none_is_told_with_a_notice() {
        let (mut realm, mut s, hat, _) = obvi_realm();
        let plain = realm.inventories.give("Bow", 9101, 1, "7d#1#2#3");
        assert_eq!(
            realm.handle(&mut s, &format!("Ox{plain}|-1")).messages,
            vec![ServerMessage::ServerNotice(texts::OBVI_EMPTY.into())]
        );
        let other = realm.inventories.give("Bow", 9103, 1, HAT_WITH_OBVI);
        assert_eq!(
            realm.handle(&mut s, &format!("Ox{other}|-1")).messages,
            vec![ServerMessage::ServerNotice(texts::OBVI_TYPE.into())]
        );
        assert_eq!(realm.handle(&mut s, "Ox9999|-1"), Reply::default(), "not in the bag");
        assert!(realm.inventories.of("Bow").iter().any(|i| i.id == hat && i.effects == HAT_WITH_OBVI), "nothing moved");
    }

    #[test]
    fn feeding_eats_one_object_and_adds_a_third_of_its_level_to_the_experience() {
        let (mut realm, mut s, hat, food) = obvi_realm();
        let done = realm.handle(&mut s, &format!("Of{hat}|-1|{food}")).messages;
        assert_eq!(done[0], ServerMessage::ItemQuantity { id: food, quantity: 1 });
        let ServerMessage::ItemsChanged(changed) = &done[1] else { panic!("{done:?}") };
        assert!(changed[0].effects.ends_with("3ce#0#0#28"), "10 + 90 / 3 = 40: {}", changed[0].effects);
        let last = realm.handle(&mut s, &format!("Of{hat}|-1|{food}")).messages;
        assert_eq!(last[0], ServerMessage::ItemRemoved(food));
        assert_eq!(realm.handle(&mut s, &format!("Of{hat}|-1|{food}")), Reply::default(), "nothing left to eat");
        assert_eq!(realm.handle(&mut s, &format!("Of{hat}|-1|{hat}")), Reply::default(), "not itself");
    }

    #[test]
    fn the_look_is_chosen_from_one_to_twenty() {
        let (mut realm, mut s, hat, _) = obvi_realm();
        let done = realm.handle(&mut s, &format!("Os{hat}|-1|12")).messages;
        let ServerMessage::ItemsChanged(changed) = &done[0] else { panic!("{done:?}") };
        assert!(changed[0].effects.contains("3cc#0#0#c"), "{}", changed[0].effects);
        assert_eq!(realm.handle(&mut s, &format!("Os{hat}|-1|21")), Reply::default());
        assert_eq!(realm.handle(&mut s, &format!("Os{hat}|-1|0")), Reply::default());
    }

    #[test]
    fn the_object_packets_are_ignored_while_a_window_is_open() {
        let (mut realm, mut s, hat, food) = obvi_realm();
        realm.handle(&mut s, "ER6|");
        assert_eq!(realm.handle(&mut s, &format!("Os{hat}|-1|3")), Reply::default());
        assert_eq!(realm.handle(&mut s, &format!("Of{hat}|-1|{food}")), Reply::default());
        assert_eq!(realm.handle(&mut s, &format!("Ox{hat}|-1")), Reply::default());
    }
}
