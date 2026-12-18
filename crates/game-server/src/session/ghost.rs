//! The exchange with the NPC that brings a ghost pet back (spec 52 §1.8, §7.6): the character puts the ghost and one
//! resurrection item in the window, the NPC shows the living pet, and when both sides are ready the ghost is resurrected
//! (`pets::resurrect_ghost`) and the window closes (`EVa`).

use super::*;
use crate::pets;

/// The kind of window the client is told (`ECK9|<npc>`) for the request `ER17|<npc>`.
const WINDOW_KIND: u8 = 9;

/// The window of the exchange that is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GhostTrade {
    npc: i64,
    /// What the character put in, by object, with the quantity.
    offered: Vec<(u32, u32)>,
    /// The character pressed ready.
    ready: bool,
}

impl Session {
    /// `ER17|<npc>`: opens the window with the NPC of the map. Nothing for a character busy with another window, in a fight,
    /// or when there is no such NPC on its map.
    pub(super) fn ghost_open(&mut self, npc: i64, world: &mut World) -> Reply {
        let Some((map, _)) = self.place else { return Reply::default() };
        let busy = self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.stable
            || self.craft.is_some()
            || self.market.is_some()
            || self.stand.is_some()
            || self.collecting.is_some()
            || self.ghost.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn));
        if busy || !world.npcs.on(map).iter().any(|a| a.id() == Some(npc)) {
            return Reply::default();
        }
        self.ghost = Some(GhostTrade { npc, offered: Vec::new(), ready: false });
        Reply { messages: vec![ServerMessage::ExchangeStarted { kind: WINDOW_KIND, target: Some(npc) }], close: false }
    }

    /// The ghost and the resurrection item of what is offered: both with one unit, and nothing else.
    fn ghost_pair(&self, world: &World, owner: &str) -> Option<u32> {
        let trade = self.ghost.as_ref()?;
        let bag = world.inventories.of(owner);
        let mut ghost = None;
        let mut potion = false;
        for (id, quantity) in &trade.offered {
            let item = bag.iter().find(|o| o.id == *id)?;
            if *quantity != 1 {
                return None;
            }
            if item.model == pets::RESURRECTION_ITEM {
                potion = true;
            } else if world.inventories.pet(*id).is_some_and(|p| p.life <= 0 && p.model != item.model) {
                ghost = Some(*id);
            } else {
                return None;
            }
        }
        ghost.filter(|_| potion && trade.offered.len() == 2)
    }

    /// `EMO+<item>|<quantity>` / `EMO-<item>|<quantity>` with the window open: puts bag objects in it or takes them out (a put
    /// is cut to what the bag has). Any change takes the ready mark back. When the window holds the ghost and the item, the
    /// NPC shows the living pet.
    pub(super) fn ghost_item(&mut self, add: bool, item: u32, quantity: u32, world: &mut World) -> Reply {
        let Some(cid) = self.selected else { return Reply::default() };
        let Some(owner) = world.characters.get(cid).map(|c| c.name.clone()) else { return Reply::default() };
        let Some(held) = world.inventories.of(&owner).into_iter().find(|o| o.id == item && o.position.is_none()) else {
            return Reply::default();
        };
        let Some(trade) = self.ghost.as_mut() else { return Reply::default() };
        let inside = trade.offered.iter().find(|(i, _)| *i == item).map_or(0, |(_, q)| *q);
        let total = if add {
            let room = held.quantity.saturating_sub(inside);
            let put = quantity.min(room);
            if put == 0 {
                return Reply::default();
            }
            inside + put
        } else {
            if quantity == 0 || quantity > inside {
                return Reply::default();
            }
            inside - quantity
        };
        trade.offered.retain(|(i, _)| *i != item);
        if total > 0 {
            trade.offered.push((item, total));
        }
        trade.ready = false;
        let mut messages = vec![
            ServerMessage::TradeReady { ready: false, player: cid.0 },
            ServerMessage::TradeItem {
                mine: true,
                item: TradeItem { add: total > 0, item, quantity: total, model: None, effects: String::new() },
            },
        ];
        if let Some(ghost) = self.ghost_pair(world, &owner) {
            if let (Some(state), Some(object)) = (
                world.inventories.pet(ghost).cloned(),
                world.inventories.of(&owner).into_iter().find(|o| o.id == ghost),
            ) {
                messages.push(ServerMessage::TradeItem {
                    mine: false,
                    item: TradeItem {
                        add: true,
                        item: state.model,
                        quantity: 1,
                        model: Some(state.model),
                        effects: object.effects,
                    },
                });
            }
        }
        Reply { messages, close: false }
    }

    /// `EK` with the window open: toggles the ready mark of the character. The NPC is ready once it shows the pet; with
    /// both ready the ghost comes back (the item is spent), the object is sent again and the window closes (`EVa`).
    pub(super) fn ghost_ready(&mut self, world: &mut World) -> Reply {
        let Some(cid) = self.selected else { return Reply::default() };
        let Some(owner) = world.characters.get(cid).map(|c| c.name.clone()) else { return Reply::default() };
        let Some(trade) = self.ghost.as_mut() else { return Reply::default() };
        trade.ready = !trade.ready;
        let ready = trade.ready;
        let mut messages = vec![ServerMessage::TradeReady { ready, player: cid.0 }];
        let Some(ghost) = self.ghost_pair(world, &owner).filter(|_| ready) else {
            return Reply { messages, close: false };
        };
        self.ghost = None;
        let now = super::pet::now(world);
        if let Some(item) = pets::resurrect_ghost(world.inventories, &owner, ghost, now) {
            messages.push(ServerMessage::ItemsChanged(vec![item]));
        }
        messages.push(ServerMessage::ExchangeEnded("a".into()));
        messages.extend(gather_sheet(world.characters, world.items, cid.0, false, world.inventories));
        crate::persist::save(world);
        Reply { messages, close: false }
    }

    /// `EV` with the window open: it closes, and nothing changes in the bag.
    pub(super) fn ghost_leave(&mut self) -> Reply {
        self.ghost = None;
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::pets::PetState;

    /// Bow, a ghost pet (7001, the living model 7000) and a resurrection item in the bag, an NPC on the map (its number last).
    fn setup() -> (Realm, Session, u32, u32, i64) {
        let (mut realm, _, _) = walking();
        realm.pets = crate::pets::Pets::parse("7000:3:5,72:7c|34:80:1:7001:7300\n").unwrap();
        realm.items = ItemTable::parse("7000:18:1:1:0:8:\n7001:18:1:1:0:8:\n8012:12:1:1:0::\n").unwrap();
        let map = realm.start.0;
        realm.npcs = crate::npcs::Npcs::parse(&format!("{map}:250:2:100:7104:100:0:-1:-1:-1:,,,,:-1\n")).unwrap();
        let ghost = realm.inventories.give("Bow", 7001, 1, "");
        realm.inventories.set_pet(ghost, PetState { life: 0, corpulence: -3, meals: 4, ..PetState::new(7000, 0) });
        let potion = realm.inventories.give("Bow", pets::RESURRECTION_ITEM, 2, "");
        let npc = realm.npcs.on(map)[0].id().unwrap();
        let s = enter(&mut realm);
        (realm, s, ghost, potion, npc)
    }

    #[test]
    fn the_ghost_and_one_item_in_the_window_bring_the_pet_back() {
        let (mut realm, mut s, ghost, potion, npc) = setup();
        assert_eq!(
            realm.handle(&mut s, &format!("ER17|{npc}")).messages,
            vec![ServerMessage::ExchangeStarted { kind: 9, target: Some(npc) }]
        );
        realm.handle(&mut s, &format!("EMO+{ghost}|1"));
        let shown = realm.handle(&mut s, &format!("EMO+{potion}|1")).messages;
        assert!(
            shown
                .iter()
                .any(|m| matches!(m, ServerMessage::TradeItem { mine: false, item } if item.model == Some(7000))),
            "the NPC shows the living pet: {shown:?}"
        );
        let wrong = realm.handle(&mut s, &format!("EMO+{potion}|1")).messages;
        assert!(
            wrong.iter().all(|m| !matches!(m, ServerMessage::TradeItem { mine: false, .. })),
            "two items are too many"
        );
        realm.handle(&mut s, &format!("EMO-{potion}|1"));
        let done = realm.handle(&mut s, "EK").messages;
        assert!(done.contains(&ServerMessage::ExchangeEnded("a".into())), "{done:?}");
        let bag = realm.inventories.of("Bow");
        assert_eq!(bag.iter().find(|i| i.id == ghost).unwrap().model, 7000, "the ghost is the living pet again");
        assert_eq!(bag.iter().find(|i| i.id == potion).unwrap().quantity, 1, "one item was spent");
        assert_eq!(realm.inventories.pet(ghost).unwrap().life, 1);
    }

    #[test]
    fn without_the_pair_the_ready_mark_changes_nothing_and_leaving_keeps_the_bag() {
        let (mut realm, mut s, ghost, potion, npc) = setup();
        realm.handle(&mut s, &format!("ER17|{npc}"));
        realm.handle(&mut s, &format!("EMO+{ghost}|1"));
        let ready = realm.handle(&mut s, "EK").messages;
        assert!(!ready.contains(&ServerMessage::ExchangeEnded("a".into())), "the item is missing");
        assert_eq!(realm.handle(&mut s, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(realm.inventories.of("Bow").iter().find(|i| i.id == potion).unwrap().quantity, 2);
        assert_eq!(realm.handle(&mut s, "ER17|-9").messages, Vec::<ServerMessage>::new(), "no such NPC");
    }
}
