//! Trades between two characters.

use super::*;

impl Session {
    /// True when this connection is in an open trade.
    pub(super) fn trading(&self, world: &World) -> bool {
        self.link.is_some_and(|conn| world.presence.trades.is_open(conn))
    }

    /// `ER1|<character>`: asks a player of the map for a trade. Refused (`ERE`) when either one is busy, in a dialog, a
    /// shop or a fight, or the character is not on the map. The invitation goes to both: `ERK<asker>|<asked>|1`.
    pub(super) fn trade_ask(&mut self, target: i64, world: &mut World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ExchangeRefused("E".into())], close: false };
        if world.presence.moderation.blocked(Block::Trades) {
            return refused; // `BLOCKTRADE`
        }
        let (Some(me), Some(id), Some((map, _))) = (self.link, self.selected, self.place) else {
            return refused;
        };
        if self.fight.is_some() || self.talk.is_some() || self.shop.is_some() || world.presence.trades.busy(me) {
            return refused;
        }
        let asked = CharacterId(target);
        let Some(other) = world.presence.find_on_map(map, asked) else {
            return refused;
        };
        let from = Player { conn: me, character: id };
        if !world.presence.trades.invite(from, Player { conn: other, character: asked }) {
            return refused;
        }
        let message = ServerMessage::ExchangeAsked { from: id.0, to: target, kind: EXCHANGE_PLAYER };
        world.presence.send_to(other, message.clone());
        Reply { messages: vec![message], close: false }
    }

    /// `EA`: accepts the invitation. The trade opens for both: `ECK1|<the other character>`.
    pub(super) fn trade_accept(&mut self, world: &mut World) -> Reply {
        if world.presence.moderation.blocked(Block::Trades) {
            return Reply::default(); // `BLOCKTRADE`
        }
        let Some(me) = self.link else {
            return Reply::default();
        };
        let Some([asker, mine]) = world.presence.trades.accept(me) else {
            return Reply::default();
        };
        world.presence.send_to(
            asker.conn,
            ServerMessage::ExchangeStarted { kind: EXCHANGE_PLAYER, target: Some(mine.character.0) },
        );
        Reply {
            messages: vec![ServerMessage::ExchangeStarted { kind: EXCHANGE_PLAYER, target: Some(asker.character.0) }],
            close: false,
        }
    }

    /// `EMO+<item>|<quantity>` / `EMO-<item>|<quantity>`: puts objects of the bag in the trade, or takes them out. The
    /// quantity is the total now in the trade. Refused silently: a worn object, one of another bag, more than the bag has,
    /// nothing to take out. Any change takes the ready marks of both sides back.
    pub(super) fn trade_item(&mut self, add: bool, item: u32, quantity: u32, world: &mut World) -> Reply {
        if world.presence.moderation.blocked(Block::Trades) {
            return Reply::default(); // `BLOCKTRADE`
        }
        let (Some(me), Some(id)) = (self.link, self.selected) else {
            return Reply::default();
        };
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let Some(object) = world.inventories.of(&owner).into_iter().find(|o| o.id == item && o.position.is_none())
        else {
            return Reply::default();
        };
        let Some((trade, s)) = world.presence.trades.trade_mut(me) else {
            return Reply::default();
        };
        let offered = trade.offers[s].items.get(&item).copied().unwrap_or(0);
        let total = if add {
            if quantity == 0 || offered.saturating_add(quantity) > object.quantity {
                return Reply::default();
            }
            offered + quantity
        } else {
            if quantity == 0 || offered == 0 {
                return Reply::default();
            }
            offered.saturating_sub(quantity)
        };
        if total == 0 {
            trade.offers[s].items.remove(&item);
        } else {
            trade.offers[s].items.insert(item, total);
        }
        let ready = trade.clear_ready();
        let players = trade.players;
        let unready = unready_messages(&ready, &players);
        let mut mine = vec![ServerMessage::TradeItem {
            mine: true,
            item: TradeItem { add, item, quantity: total, model: None, effects: String::new() },
        }];
        mine.extend(unready.iter().cloned());
        let mut theirs = vec![ServerMessage::TradeItem {
            mine: false,
            item: TradeItem { add, item, quantity: total, model: Some(object.model), effects: object.effects.clone() },
        }];
        theirs.extend(unready);
        route(mine, players[1 - s].conn, theirs, world)
    }

    /// `EMG<kamas>`: sets the kamas this side offers. Refused silently above the kamas of the character. Any change
    /// takes the ready marks of both sides back.
    pub(super) fn trade_kamas(&mut self, kamas: i64, world: &mut World) -> Reply {
        if world.presence.moderation.blocked(Block::Trades) {
            return Reply::default(); // `BLOCKTRADE`
        }
        let (Some(me), Some(id)) = (self.link, self.selected) else {
            return Reply::default();
        };
        let Ok(offered) = u64::try_from(kamas) else {
            return Reply::default();
        };
        let Some(have) = world.characters.get(id).map(|c| c.kamas) else {
            return Reply::default();
        };
        if offered > have {
            return Reply::default();
        }
        let Some((trade, s)) = world.presence.trades.trade_mut(me) else {
            return Reply::default();
        };
        trade.offers[s].kamas = offered;
        let ready = trade.clear_ready();
        let players = trade.players;
        let unready = unready_messages(&ready, &players);
        let mut mine = vec![ServerMessage::TradeKamas { mine: true, kamas }];
        mine.extend(unready.iter().cloned());
        let mut theirs = vec![ServerMessage::TradeKamas { mine: false, kamas }];
        theirs.extend(unready);
        route(mine, players[1 - s].conn, theirs, world)
    }

    /// `EK`: toggles the ready mark of this side (`EK1<character>` or `EK0<character>` to both). When both are ready the
    /// trade is done at once (see `swap`), and the trade ends for both.
    pub(super) fn trade_ready(&mut self, world: &mut World) -> Reply {
        if world.presence.moderation.blocked(Block::Trades) {
            return Reply::default(); // `BLOCKTRADE`
        }
        let (Some(me), Some(id)) = (self.link, self.selected) else {
            return Reply::default();
        };
        let Some((trade, s)) = world.presence.trades.trade_mut(me) else {
            return Reply::default();
        };
        let now = !trade.offers[s].ready;
        trade.offers[s].ready = now;
        let both = trade.offers.iter().all(|o| o.ready);
        let players = trade.players;
        let mark = ServerMessage::TradeReady { ready: now, player: id.0 };
        if !both {
            return route(vec![mark.clone()], players[1 - s].conn, vec![mark], world);
        }
        let Some(trade) = world.presence.trades.take(me) else {
            return Reply::default();
        };
        let sides = Self::swap(&trade, world).unwrap_or_else(|| {
            [vec![ServerMessage::ExchangeEnded(String::new())], vec![ServerMessage::ExchangeEnded(String::new())]]
        });
        let mut mine = vec![mark.clone()];
        mine.extend(sides[s].iter().cloned());
        let mut theirs = vec![mark];
        theirs.extend(sides[1 - s].iter().cloned());
        route(mine, players[1 - s].conn, theirs, world)
    }

    /// The swap of a trade whose two sides are ready: objects and kamas change owner, the sheets and the weights follow,
    /// and the bags and characters are written. Refused as a whole (None, nothing changes) when an offer no longer fits
    /// the bag or the kamas of its side. Returns what each side is told, the end of the trade included.
    pub(super) fn swap(trade: &Trade, world: &mut World) -> Option<[Vec<ServerMessage>; 2]> {
        let mut owners: [String; 2] = [String::new(), String::new()];
        let mut kamas = [0u64; 2];
        for i in 0..2 {
            let c = world.characters.get(trade.players[i].character)?;
            owners[i] = c.name.clone();
            kamas[i] = trade.offers[i].kamas;
            if c.kamas < kamas[i] {
                return None;
            }
            for (&item, &quantity) in &trade.offers[i].items {
                let object =
                    world.inventories.of(&owners[i]).into_iter().find(|o| o.id == item && o.position.is_none())?;
                if object.quantity < quantity {
                    return None;
                }
            }
        }
        let mut messages: [Vec<ServerMessage>; 2] = [Vec::new(), Vec::new()];
        for i in 0..2 {
            let j = 1 - i;
            for (&item, &quantity) in &trade.offers[i].items {
                let object = world.inventories.of(&owners[i]).into_iter().find(|o| o.id == item)?;
                let left = world.inventories.take(&owners[i], item, quantity)?;
                messages[i].push(if left == 0 {
                    ServerMessage::ItemRemoved(item)
                } else {
                    ServerMessage::ItemQuantity { id: item, quantity: left }
                });
                let before = world.inventories.next_id();
                let got = world.inventories.add(&owners[j], object.model, quantity, &object.effects);
                let received: Vec<CarriedItem> =
                    world.inventories.of(&owners[j]).into_iter().filter(|o| o.id == got || o.id >= before).collect();
                if !received.is_empty() {
                    messages[j].push(ServerMessage::ItemsAdded(received));
                }
            }
        }
        // each side loses its offer and gets the other one (the kamas were checked above)
        let mut next = [0u64; 2];
        for i in 0..2 {
            let c = world.characters.get(trade.players[i].character)?;
            next[i] = c.kamas - kamas[i] + kamas[1 - i];
        }
        for (player, kamas) in trade.players.iter().zip(next) {
            if let Some(c) = world.characters.get_mut(player.character) {
                c.kamas = kamas;
            }
        }
        for (player, out) in trade.players.iter().zip(messages.iter_mut()) {
            if let Some(c) = world.characters.get(player.character) {
                out.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
                out.push(pods_of(c, world.items, world.inventories));
            }
            out.push(ServerMessage::ExchangeEnded(String::new()));
        }
        save_shop(world);
        Some(messages)
    }

    /// `EV` while a trade or an invitation is on: both sides are told it ended, nothing changes.
    pub(super) fn trade_leave(&mut self, world: &mut World) -> Reply {
        let Some(me) = self.link else {
            return Reply::default();
        };
        for other in world.presence.trades.close(me) {
            world.presence.send_to(other, ServerMessage::ExchangeEnded(String::new()));
        }
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }

    /// `EV`: ends the trade or the invitation of this connection when there is one, else leaves the shop.
    pub(super) fn leave_exchange(&mut self, world: &mut World) -> Reply {
        if self.stand.is_some() {
            return self.stand_leave();
        }
        if self.market.is_some() {
            return self.market_leave();
        }
        if self.collecting.is_some() {
            return self.collector_close(world);
        }
        if self.house.chest.is_some() {
            return self.chest_leave(world);
        }
        if self.bank {
            return self.bank_leave();
        }
        if self.ghost.is_some() {
            return self.ghost_leave();
        }
        if self.craft.is_some() {
            return self.leave_craft();
        }
        if self.stable {
            return self.stable_leave(world);
        }
        if self.link.is_some_and(|conn| world.presence.trades.busy(conn)) {
            self.trade_leave(world)
        } else {
            self.shop_leave()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::session::test_support::*;

    #[test]
    fn a_trade_swaps_objects_and_kamas_once_both_are_ready() {
        let (mut realm, mut a, mut b, rx_a, rx_b) = two_traders(500);
        let object = realm.inventories.give("Bow", 9201, 3, "");
        let (rx_a, rx_b) = (rx_a, rx_b);
        invited(&mut realm, &mut a, &mut b);
        assert_eq!(heard(&rx_b), vec![ServerMessage::ExchangeAsked { from: 1, to: 2, kind: 1 }]);
        assert_eq!(heard(&rx_a), vec![ServerMessage::ExchangeStarted { kind: 1, target: Some(2) }]);
        realm.handle(&mut a, &format!("EMO+{object}|2"));
        assert_eq!(
            heard(&rx_b),
            vec![ServerMessage::TradeItem {
                mine: false,
                item: TradeItem { add: true, item: object, quantity: 2, model: Some(9201), effects: String::new() },
            }]
        );
        realm.handle(&mut a, "EMG40");
        heard(&rx_b);
        assert_eq!(
            realm.handle(&mut a, "EK").messages,
            vec![ServerMessage::TradeReady { ready: true, player: 1 }],
            "one side ready is not a trade"
        );
        heard(&rx_b);
        let done = realm.handle(&mut b, "EK").messages;
        assert_eq!(done[0], ServerMessage::TradeReady { ready: true, player: 2 });
        assert_eq!(done.last(), Some(&ServerMessage::ExchangeEnded(String::new())));
        assert!(done.iter().any(
            |m| matches!(m, ServerMessage::ItemsAdded(v) if v.len() == 1 && v[0].model == 9201 && v[0].quantity == 2)
        ));
        assert!(heard(&rx_a).contains(&ServerMessage::ItemQuantity { id: object, quantity: 1 }));
        assert_eq!(realm.inventories.of("Bow").iter().find(|o| o.id == object).map(|o| o.quantity), Some(1));
        let breeze = realm.inventories.of("Breeze");
        assert_eq!(breeze.len(), 1);
        assert_eq!((breeze[0].model, breeze[0].quantity, breeze[0].position), (9201, 2, None));
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 460);
        assert_eq!(realm.characters.named("Breeze").unwrap().kamas, 40);
        assert!(!realm.presence.trades.busy(1) && !realm.presence.trades.busy(2), "the trade is over for both");
    }

    #[test]
    fn leaving_the_trade_ends_it_for_both_and_changes_nothing() {
        let (mut realm, mut a, mut b, rx_a, _rx_b) = two_traders(500);
        let object = realm.inventories.give("Bow", 9201, 3, "");
        invited(&mut realm, &mut a, &mut b);
        realm.handle(&mut a, &format!("EMO+{object}|1"));
        heard(&rx_a);
        assert_eq!(realm.handle(&mut b, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(heard(&rx_a), vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(realm.inventories.of("Bow")[0].quantity, 3);
        assert!(realm.inventories.of("Breeze").is_empty());
        assert_eq!(realm.handle(&mut a, "EK"), Reply::default(), "no trade, nothing answered");
    }

    #[test]
    fn changing_the_offer_after_ready_takes_the_ready_marks_back() {
        let (mut realm, mut a, mut b, rx_a, rx_b) = two_traders(500);
        invited(&mut realm, &mut a, &mut b);
        realm.handle(&mut a, "EK");
        heard(&rx_a);
        heard(&rx_b);
        assert_eq!(
            realm.handle(&mut a, "EMG10").messages,
            vec![
                ServerMessage::TradeKamas { mine: true, kamas: 10 },
                ServerMessage::TradeReady { ready: false, player: 1 }
            ]
        );
        assert_eq!(
            heard(&rx_b),
            vec![
                ServerMessage::TradeKamas { mine: false, kamas: 10 },
                ServerMessage::TradeReady { ready: false, player: 1 }
            ]
        );
        assert_eq!(
            realm.handle(&mut b, "EK").messages,
            vec![ServerMessage::TradeReady { ready: true, player: 2 }],
            "a is not ready any more: no swap"
        );
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 500, "nothing moved");
        assert_eq!(realm.characters.named("Breeze").unwrap().kamas, 0);
    }

    #[test]
    fn cancelling_before_the_accept_ends_the_invitation_for_both() {
        let (mut realm, mut a, mut b, rx_a, rx_b) = two_traders(500);
        realm.handle(&mut a, "ER1|2");
        heard(&rx_b);
        assert_eq!(realm.handle(&mut a, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(heard(&rx_b), vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(realm.handle(&mut b, "EA"), Reply::default(), "the invitation is gone");
        assert!(heard(&rx_a).is_empty());
    }

    #[test]
    fn refusals_leave_the_trade_as_it_was() {
        let (mut realm, mut a, mut b, _rx_a, _rx_b) = two_traders(500);
        let refused = vec![ServerMessage::ExchangeRefused("E".into())];
        assert_eq!(realm.handle(&mut a, "ER1|1").messages, refused, "not itself");
        assert_eq!(realm.handle(&mut a, "ER1|99").messages, refused, "nobody with that character");
        let object = realm.inventories.give("Bow", 9201, 3, "");
        let other = realm.inventories.give("Breeze", 9202, 1, "");
        invited(&mut realm, &mut a, &mut b);
        assert_eq!(realm.handle(&mut b, "ER1|1").messages, refused, "busy: already in a trade");
        assert_eq!(realm.handle(&mut a, "ER1|2").messages, refused, "busy: already in a trade");
        assert_eq!(realm.handle(&mut a, &format!("EMO+{other}|1")).messages, vec![], "object of another bag");
        assert_eq!(realm.handle(&mut a, &format!("EMO+{object}|4")).messages, vec![], "more than the bag has");
        assert_eq!(realm.handle(&mut a, &format!("EMO+{object}|0")).messages, vec![], "no quantity");
        assert_eq!(realm.handle(&mut a, "EMG501").messages, vec![], "more kamas than it has");
        assert_eq!(realm.handle(&mut a, "EMG-1").messages, vec![], "negative kamas");
        realm.inventories.set_position("Bow", object, Some(1));
        assert_eq!(realm.handle(&mut a, &format!("EMO+{object}|1")).messages, vec![], "worn object");
        realm.inventories.set_position("Bow", object, None);
        realm.presence.leave(2);
        assert_eq!(realm.handle(&mut a, "EK"), Reply::default(), "leaving the map ended the trade");
        assert!(!realm.presence.trades.busy(1));
    }

    #[test]
    fn a_player_who_left_the_map_cannot_be_asked() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = two_traders(500);
        realm.presence.leave(2);
        assert_eq!(realm.handle(&mut a, "ER1|2").messages, vec![ServerMessage::ExchangeRefused("E".into())]);
    }
}
