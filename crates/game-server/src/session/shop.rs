//! NPC shops: open, buy and sell.

use super::*;
use crate::conditions;
use crate::shops::Currency;

/// `DQ` of a question of the dialog table: its parameters and the answers it offers. None for a question not in the table.
/// Writes the objects and the characters after a purchase or a sale; a write that fails is printed, the answer stays.
pub(super) fn save_shop(world: &World) {
    crate::persist::save(world);
}

/// The most the game lets one purchase ask for.
const MAX_BUY: u32 = 100_000;

/// Takes `count` objects of the model `currency` out of the bag of `owner` (never the worn ones), when the bag has that
/// many; the packets of what went (`OR` or `OQ`). None, and nothing taken, when it has fewer.
fn pay_with_item(world: &mut World, owner: &str, currency: u32, count: u64) -> Option<Vec<ServerMessage>> {
    let stacks: Vec<(u32, u32)> = world
        .inventories
        .of(owner)
        .into_iter()
        .filter(|i| i.model == currency && i.position.is_none())
        .map(|i| (i.id, i.quantity))
        .collect();
    if stacks.iter().map(|(_, q)| u64::from(*q)).sum::<u64>() < count {
        return None;
    }
    let mut left = count;
    let mut messages = Vec::new();
    for (id, quantity) in stacks {
        if left == 0 {
            break;
        }
        let take = u32::try_from(left.min(u64::from(quantity))).unwrap_or(quantity);
        let rest = world.inventories.take(owner, id, take)?;
        messages.push(if rest == 0 {
            ServerMessage::ItemRemoved(id)
        } else {
            ServerMessage::ItemQuantity { id, quantity: rest }
        });
        left -= u64::from(take);
    }
    Some(messages)
}

/// How the NPC model sells `item`: the table's offer, or the plain one (the price of the item table, in kamas) for an
/// item a command put on sale; none for an item taken off sale.
fn shop_offer(world: &World, npc: u32, item: u32) -> Option<crate::shops::Offer> {
    let edits = &world.presence.edits;
    if edits.shop_items(npc, world.shops.items(npc)).contains(&item) {
        return world.shops.offer(npc, item).or_else(|| {
            edits.shop_has_added(npc, item).then_some(crate::shops::Offer {
                model: item,
                tiers: vec![crate::shops::PriceTier {
                    price: None,
                    currency: crate::shops::Currency::Kamas,
                    condition: String::new(),
                }],
            })
        });
    }
    None
}

/// Builds the condition facts for the currently selected character.
fn buyer_facts(world: &World, session: &Session) -> conditions::Facts {
    let id = session.selected.expect("shop requires selected character");
    let c = world.characters.get(id).expect("character exists");
    let worn = worn_bonus(c, world.inventories, world.items);
    crate::session::login::facts_of(c, &worn, world.inventories, world.quest_books)
}

impl Session {
    /// `ER0|<actor>`: opens the shop of the NPC with this actor number. The NPC must be on the map of the character, its
    /// model must sell an item the item table prices, and no dialog or fight may be on; otherwise refused (`ERE`).
    /// Opened: `ECK0|<actor>`, then the offers (`EL`), each one at the price for this buyer.
    pub(super) fn shop_open(&mut self, actor: i64, world: &World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ExchangeRefused("E".into())], close: false };
        let Some((map, _)) = self.place else {
            return refused;
        };
        if self.selected.is_none()
            || self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.stand.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn))
        {
            return refused;
        }
        let model = world
            .npcs_on(map)
            .iter()
            .find(|npc| npc.id() == Some(actor))
            .and_then(|npc| npc.name().parse::<u32>().ok());
        let Some(model) = model else {
            return refused;
        };
        let facts = buyer_facts(world, self);
        let offers: Vec<ShopOffer> = world
            .presence
            .edits
            .shop_items(model, world.shops.items(model))
            .iter()
            .filter_map(|&item| {
                let table = world.items.get(item)?.price;
                let _offer = shop_offer(world, model, item)?;
                let tier = world.shops.tier_for(model, item, &facts)?;
                let price = tier.price.unwrap_or(table);
                Some(ShopOffer {
                    model: item,
                    effects: String::new(),
                    currency: match tier.currency {
                        Currency::Item(currency) => Some(currency),
                        _ => None,
                    },
                    price: i64::from(price),
                    rest: ";".into(),
                })
            })
            .collect();
        if offers.is_empty() {
            return refused;
        }
        self.shop = Some(model);
        Reply {
            messages: vec![
                ServerMessage::ExchangeStarted { kind: 0, target: Some(actor) },
                ServerMessage::ShopOffers(offers),
            ],
            close: false,
        }
    }

    /// `EB<model>|<quantity>`: buys from the open shop an item it sells, at the price for this buyer times the quantity.
    /// The kamas must cover it; otherwise refused (`EBE`). Bought: the object goes to the bag (`OAKO`), the sheet, `EBK`.
    pub(super) fn shop_buy(&mut self, model: u32, quantity: u32, world: &mut World) -> Reply {
        let Some(npc) = self.shop else {
            return Reply::default();
        };
        let refused = Reply { messages: vec![ServerMessage::BuyRefused], close: false };
        let Some(id) = self.selected else {
            return refused;
        };
        // the game answers nothing to a quantity above 100000, and one pet at a time (spec 41 §4t)
        if quantity > MAX_BUY {
            return Reply::default();
        }
        if quantity > 1 && world.items.get(model).is_some_and(|m| m.kind == crate::pets::PET_KIND) {
            return Reply {
                messages: vec![ServerMessage::ServerNotice(super::merchant::texts::PET_ONE_ONLY.into())],
                close: false,
            };
        }
        let facts = buyer_facts(world, self);
        let table = world.items.get(model).map(|m| m.price);
        let tier = world.shops.tier_for(npc, model, &facts);
        let _offer = shop_offer(world, npc, model);
        let unit = table.zip(tier.clone()).map(|(t, tier)| u64::from(tier.price.unwrap_or(t)));
        let total = unit.map(|u| u.saturating_mul(u64::from(quantity)));
        let Some(total) = total else {
            return refused;
        };
        let Some(tier) = tier else {
            return refused;
        };
        if quantity == 0 {
            return refused;
        }
        let Some(c) = world.characters.get(id) else {
            return refused;
        };
        let (owner, account) = (c.name.clone(), c.account.clone());
        let mut messages = Vec::new();
        match tier.currency {
            Currency::Kamas => {
                if c.kamas < total {
                    return refused;
                }
            }
            // the points of the account are in the store: the price is taken from them at once
            Currency::Points => {
                if !world.characters.spend_points(&account, total) {
                    return refused;
                }
            }
            Currency::Item(currency) => match pay_with_item(world, &owner, currency, total) {
                Some(taken) => messages = taken,
                None => return refused,
            },
        }
        if tier.currency == Currency::Kamas {
            if let Some(c) = world.characters.get_mut(id) {
                c.kamas -= total;
            }
        }
        let object = world.inventories.create(world.items, &owner, model, quantity, false, world.clock_ms);
        let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == object) else {
            return refused;
        };
        messages.push(ServerMessage::ItemsAdded(vec![item]));
        if let Some(c) = world.characters.get(id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        messages.push(ServerMessage::BuyAccepted);
        save_shop(world);
        Reply { messages, close: false }
    }

    /// `ES<item>|<quantity>`: sells to the open shop an object of the bag that is not worn. Each unit gives the price of
    /// its model in the table divided by ten. Refused (`ESE`) when the object is not in the bag, its model has no price,
    /// or the quantity is none. Sold: the object goes or loses the units (`OR` or `OQ`), the sheet, `ESK`.
    pub(super) fn shop_sell(&mut self, item: u32, quantity: u32, world: &mut World) -> Reply {
        if self.shop.is_none() {
            return Reply::default();
        }
        let refused = Reply { messages: vec![ServerMessage::SellRefused], close: false };
        let Some(id) = self.selected else {
            return refused;
        };
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return refused;
        };
        let Some(object) = world.inventories.of(&owner).into_iter().find(|i| i.id == item && i.position.is_none())
        else {
            return refused;
        };
        let Some(unit) = world.items.get(object.model).map(|m| u64::from(m.price) / 10) else {
            return refused;
        };
        let sold = quantity.min(object.quantity);
        if sold == 0 {
            return refused;
        }
        let Some(left) = world.inventories.take(&owner, item, sold) else {
            return refused;
        };
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(item)
        } else {
            ServerMessage::ItemQuantity { id: item, quantity: left }
        }];
        if let Some(c) = world.characters.get_mut(id) {
            c.kamas = c.kamas.saturating_add(unit * u64::from(sold));
        }
        if let Some(c) = world.characters.get(id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        messages.push(ServerMessage::SellAccepted);
        save_shop(world);
        Reply { messages, close: false }
    }

    /// `EV`: leaves the open shop (`EV` back, with nothing after it). Without a shop open nothing is written.
    pub(super) fn shop_leave(&mut self) -> Reply {
        if self.shop.take().is_none() {
            return Reply::default();
        }
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::session::test_support::*;

    #[test]
    fn shop_opens_with_the_priced_offers_and_other_npcs_or_a_shop_already_open_are_refused() {
        let (mut realm, mut s) = shop_realm(0);
        assert_eq!(
            realm.handle(&mut s, "ER0|-1").messages,
            vec![
                ServerMessage::ExchangeStarted { kind: 0, target: Some(-1) },
                ServerMessage::ShopOffers(vec![offer(9101, 40), offer(9102, 100)]),
            ]
        );
        assert_eq!(
            realm.handle(&mut s, "ER0|-1").messages,
            vec![ServerMessage::ExchangeRefused("E".into())],
            "one shop"
        );
        assert_eq!(realm.handle(&mut s, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert_eq!(
            realm.handle(&mut s, "ER0|-2").messages,
            vec![ServerMessage::ExchangeRefused("E".into())],
            "no shop"
        );
        assert_eq!(realm.handle(&mut s, "EV"), Reply::default(), "nothing open, nothing written");
    }

    #[test]
    fn an_offer_in_account_points_takes_them_from_the_store_and_is_refused_when_they_fall_short() {
        let (mut realm, mut s) = shop_realm(0);
        realm.shops = Shops::parse("7001:9101@30@-2\n").unwrap();
        let (characters, store) = crate::persist::testing::stored("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.characters = characters;
        let hash = store::password::hash("password").unwrap();
        let account = store::Account {
            name: "conta".into(),
            password_hash: hash,
            nickname: "Nick".into(),
            question: String::new(),
            answer: String::new(),
            points: 50,
        };
        store.put_accounts(&[account]).unwrap();
        realm.handle(&mut s, "ER0|-1");
        let bought = realm.handle(&mut s, "EB9101|1").messages;
        assert_eq!(bought.last(), Some(&ServerMessage::BuyAccepted), "{bought:?}");
        assert_eq!(store.account_secrets("conta").unwrap().map(|(_, points)| points), Some(20), "30 of the 50 points");
        assert_eq!(realm.handle(&mut s, "EB9101|1").messages, vec![ServerMessage::BuyRefused], "20 are not enough");
        assert_eq!(store.account_secrets("conta").unwrap().map(|(_, points)| points), Some(20), "nothing taken");
        assert_eq!(realm.inventories.of("Bow").len(), 1, "one bought");
    }

    #[test]
    fn buying_takes_the_price_and_refuses_without_kamas_or_an_offer() {
        let (mut realm, mut s) = shop_realm(130);
        realm.handle(&mut s, "ER0|-1");
        let bought = realm.handle(&mut s, "EB9101|1").messages;
        assert!(
            matches!(&bought[..], [ServerMessage::ItemsAdded(v), ServerMessage::Stats(_), ServerMessage::Pods { .. }, ServerMessage::BuyAccepted]
                if v.len() == 1 && v[0].model == 9101 && v[0].quantity == 1 && v[0].position.is_none()),
            "{bought:?}"
        );
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 90);
        assert_eq!(
            realm.handle(&mut s, "EB9102|1").messages,
            vec![ServerMessage::BuyRefused],
            "90 kamas, 100 needed at 1"
        );
        assert_eq!(realm.handle(&mut s, "EB9102|2").messages, vec![ServerMessage::BuyRefused], "two cost 200");
        assert_eq!(realm.handle(&mut s, "EB9103|1").messages, vec![ServerMessage::BuyRefused], "no price");
        assert_eq!(realm.handle(&mut s, "EB9101|0").messages, vec![ServerMessage::BuyRefused], "no quantity");
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 90, "refusals take nothing");
        assert_eq!(realm.inventories.of("Bow").len(), 1);
    }

    #[test]
    fn a_character_without_kamas_cannot_buy() {
        let (mut realm, mut s) = shop_realm(39);
        realm.handle(&mut s, "ER0|-1");
        assert_eq!(realm.handle(&mut s, "EB9101|1").messages, vec![ServerMessage::BuyRefused]);
        assert!(realm.inventories.of("Bow").is_empty());
    }

    #[test]
    fn selling_gives_a_tenth_of_the_price_and_takes_the_object_out_of_the_bag() {
        let (mut realm, mut s) = shop_realm(0);
        realm.handle(&mut s, "ER0|-1");
        let id = realm.inventories.give("Bow", 9101, 3, "");
        assert_eq!(
            realm
                .handle(&mut s, &format!("ES{id}|2"))
                .messages
                .into_iter()
                .filter(|m| !matches!(m, ServerMessage::Pods { .. }))
                .collect::<Vec<_>>(),
            vec![
                ServerMessage::ItemQuantity { id, quantity: 1 },
                ServerMessage::Stats(match realm.characters.named("Bow") {
                    Some(c) => sheet(c, &Bonus::default()),
                    None => panic!("Bow"),
                }),
                ServerMessage::SellAccepted,
            ]
        );
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 8, "2 units at 40 / 10");
        assert_eq!(realm.handle(&mut s, &format!("ES{id}|5")).messages.last(), Some(&ServerMessage::SellAccepted));
        assert!(realm.inventories.of("Bow").is_empty(), "the last unit leaves the bag");
        assert_eq!(realm.characters.named("Bow").unwrap().kamas, 12, "1 unit more at 4");
        assert_eq!(realm.handle(&mut s, &format!("ES{id}|1")).messages, vec![ServerMessage::SellRefused], "gone");
        assert_eq!(realm.handle(&mut s, "ES9999|1").messages, vec![ServerMessage::SellRefused], "not in the bag");
    }

    #[test]
    fn a_workshop_opens_for_a_known_job_on_a_ready_object_with_its_places() {
        let (mut realm, mut s, _rx) = craftsman();
        let opened = realm.handle(&mut s, "GA500200;101");
        assert_eq!(
            opened.messages,
            vec![ServerMessage::CraftStarted { kind: EXCHANGE_CRAFT, slots: 4, skill: 101 }],
            "level 10 opens with level / 20 + 4 places"
        );
        assert!(s.craft.is_some());
    }

    #[test]
    fn leaving_the_workshop_closes_it_and_the_ingredients_stay_in_the_bag() {
        let (mut realm, mut s, _rx) = craftsman();
        let ingredient = realm.inventories.give("Bow", 9101, 1, "");
        realm.handle(&mut s, "GA500200;101");
        realm.handle(&mut s, &format!("EMO+{ingredient}|1"));
        let closed = realm.handle(&mut s, "EV");
        assert_eq!(closed.messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert!(s.craft.is_none());
        assert_eq!(bag_of_bow(&realm), vec![(9101, 1)]);
    }

    /// Two players with different levels see different prices for the same item from the same NPC.
    /// The shop data has a conditional tier: high level (PL>10) pays 50, low level (PL<11) pays 30.
    #[test]
    fn per_player_price_different_for_high_and_low_level() {
        // High level character (level 20)
        let (mut realm_high, mut s_high) = shop_realm(200);
        realm_high.shops = Shops::parse("7001:9101@50@@PL>10|30@@PL<11").unwrap();
        realm_high.items = ItemTable::parse("9101:10:1:1:40::\n").unwrap();
        let high_id = realm_high.characters.named("Bow").unwrap().id;
        realm_high.characters.get_mut(high_id).unwrap().level = 20;

        // Low level character (level 5)
        let (mut realm_low, mut s_low) = shop_realm(200);
        realm_low.shops = Shops::parse("7001:9101@50@@PL>10|30@@PL<11").unwrap();
        realm_low.items = ItemTable::parse("9101:10:1:1:40::\n").unwrap();
        let low_id = realm_low.characters.named("Bow").unwrap().id;
        realm_low.characters.get_mut(low_id).unwrap().level = 5;

        // Both open the shop of NPC -1 (model 7001)
        let opened_high = realm_high.handle(&mut s_high, "ER0|-1");
        let offers_high = match &opened_high.messages[1] {
            ServerMessage::ShopOffers(o) => o,
            _ => panic!("expected ShopOffers"),
        };
        let opened_low = realm_low.handle(&mut s_low, "ER0|-1");
        let offers_low = match &opened_low.messages[1] {
            ServerMessage::ShopOffers(o) => o,
            _ => panic!("expected ShopOffers"),
        };
        // High level sees price 50, low level sees price 30
        assert_eq!(offers_high[0].price, 50, "high level player sees high price");
        assert_eq!(offers_low[0].price, 30, "low level player sees low price");
    }
}
