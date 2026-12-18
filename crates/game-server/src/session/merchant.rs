//! The stand of a character and the merchant mode (spec 41 §33): `ER6` opens the own stand, where objects of the bag are put
//! with a price for one (`EMO+`) or taken back (`EMO-`); `Eq` asks the tax of leaving the character as a merchant and
//! `EQ` pays it: the character stays on its map, not connected, and the others open its stand (`ER4`) and buy from it
//! (`EB`). The state is in `crate::merchants`; the objects stay in the inventory in the name of the stand.

use super::dialog::im_message;
use super::*;
use crate::merchants::{self, Placed};
use retro_protocol::inventory::StoreLine;

/// What the player reads from the stands and the artisans (pt-BR, all in this one place).
pub mod texts {
    pub const NO_ARTISAN: &str = "Nenhum artesão com oficina pública encontrado para este ofício.";
    pub const OBVI_TYPE: &str = "Este equipamento não aceita um obvijevan.";
    pub const OBVI_EMPTY: &str = "Não há obvijevan neste objeto.";
    pub const PET_ONE_ONLY: &str = "Você só pode comprar um mascote por vez.";
    pub const BAG_FULL: &str = "Você carrega peso demais para colher ou pescar.";
}

/// The stand window the character has open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StandUse {
    /// The own stand (`ER6`): put and take back.
    Own,
    /// The stand of the merchant with this character number (`ER4`): only buy.
    At(i64),
}

/// `Im123`: nothing on the stand. `Im125;<n>`: the map has all the merchants it takes. `Im176`: the kamas do not cover
/// the tax.
const EMPTY_STAND: &str = "123";
const MAP_FULL: &str = "125";
/// `Im113`: the map takes no merchant.
const MAP_FORBIDDEN: &str = "113";
const NO_KAMAS_FOR_TAX: &str = "176";

/// The message that tells the bag the object `id` of `bag` changed: the object, or its new total.
fn bag_message(world: &World, bag: &str, id: u32) -> Option<ServerMessage> {
    world
        .inventories
        .of(bag)
        .into_iter()
        .find(|i| i.id == id)
        .map(|i| ServerMessage::ItemQuantity { id, quantity: i.quantity })
}

/// Puts `quantity` of the object in the bag of `bag` and tells it: a new object (`OAKO`) or the new total of the one it
/// joined (`OQ`).
fn give_to_bag(world: &mut World, bag: &str, model: u32, effects: &str, quantity: u32) -> Option<ServerMessage> {
    let joined = world.inventories.similar(bag, model, effects).is_some();
    let id = world.inventories.add(bag, model, quantity, effects);
    if joined {
        bag_message(world, bag, id)
    } else {
        world.inventories.of(bag).into_iter().find(|i| i.id == id).map(|i| ServerMessage::ItemsAdded(vec![i]))
    }
}

/// The lines of the stand of `character`: what is on it with the price of one.
fn stand_lines(world: &World, character: i64, name: &str) -> Vec<StoreLine> {
    let held = world.inventories.of(&merchants::owner(name));
    let Some(stand) = world.presence.merchants.stand(character) else { return Vec::new() };
    stand
        .prices
        .iter()
        .filter_map(|(object, price)| {
            let i = held.iter().find(|i| i.id == *object)?;
            Some(StoreLine {
                id: i.id,
                quantity: i.quantity,
                model: i.model,
                effects: i.effects.clone(),
                price: *price,
            })
        })
        .collect()
}

impl Session {
    /// True when a window is open that a stand cannot open over.
    fn stand_busy(&self, world: &World) -> bool {
        self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.craft.is_some()
            || self.bank
            || self.stable
            || self.collecting.is_some()
            || self.house.chest.is_some()
            || self.market.is_some()
            || self.stand.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn))
    }

    /// `ER6|`: opens the own stand: `ECK6`, then what is on it (`EL`).
    pub(super) fn stand_open_own(&mut self, world: &mut World) -> Reply {
        let Some(id) = self.selected else { return Reply::default() };
        let Some(name) = world.characters.get(id).map(|c| c.name.clone()) else { return Reply::default() };
        if self.place.is_none() || self.stand_busy(world) {
            return Reply::default();
        }
        self.stand = Some(StandUse::Own);
        let lines = stand_lines(world, id.0, &name);
        Reply {
            messages: vec![ServerMessage::ExchangeStarted { kind: 6, target: None }, ServerMessage::StoreList(lines)],
            close: false,
        }
    }

    /// `ER4|<merchant>`: opens the stand of a merchant standing on the map of the character: `ECK4|<merchant>`, then what
    /// is on it. Nothing for a character that is not a merchant of this map, or oneself.
    pub(super) fn stand_open_at(&mut self, seller: i64, world: &mut World) -> Reply {
        let (Some(id), Some((map, _))) = (self.selected, self.place) else { return Reply::default() };
        if seller == id.0 || self.stand_busy(world) {
            return Reply::default();
        }
        if world.presence.merchants.placed(seller).is_none_or(|p| p.map != map) {
            return Reply::default();
        }
        let Some(name) = world.characters.get(CharacterId(seller)).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        self.stand = Some(StandUse::At(seller));
        let lines = stand_lines(world, seller, &name);
        Reply {
            messages: vec![
                ServerMessage::ExchangeStarted { kind: 4, target: Some(seller) },
                ServerMessage::StoreList(lines),
            ],
            close: false,
        }
    }

    fn stand_save(world: &World) {
        crate::persist::save(world);
        crate::persist::save_merchants(world);
    }

    /// The pods and the sheet after the bag or the kamas changed.
    fn stand_sheet(world: &World, id: CharacterId, with_stats: bool) -> Vec<ServerMessage> {
        gather_sheet(world.characters, world.items, id.0, with_stats, world.inventories)
    }

    /// `EMO+<object>|<quantity>|<price>` in the own stand: puts the quantity (no more than the bag has) of an object of the
    /// bag on the stand at that price for one. An object already on the stand only gets the new price. Nothing for a worn
    /// object, one that is not in the bag, a quantity of none or a price of none.
    pub(super) fn stand_add(&mut self, item: u32, quantity: u32, price: u64, world: &mut World) -> Reply {
        let (Some(StandUse::Own), Some(id)) = (self.stand, self.selected) else { return Reply::default() };
        let Some(name) = world.characters.get(id).map(|c| c.name.clone()) else { return Reply::default() };
        let stand_owner = merchants::owner(&name);
        if price == 0 {
            return Reply::default();
        }
        if world.presence.merchants.price(id.0, item).is_some() {
            world.presence.merchants.set_price(id.0, item, price);
            Self::stand_save(world);
            return Reply { messages: vec![ServerMessage::StoreList(stand_lines(world, id.0, &name))], close: false };
        }
        let Some(object) = world.inventories.of(&name).into_iter().find(|i| i.id == item && i.position.is_none())
        else {
            return Reply::default();
        };
        let moved = quantity.min(object.quantity);
        if moved == 0 {
            return Reply::default();
        }
        let Some(left) = world.inventories.take(&name, item, moved) else { return Reply::default() };
        let holder = world.inventories.add(&stand_owner, object.model, moved, &object.effects);
        world.presence.merchants.set_price(id.0, holder, price);
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(item)
        } else {
            ServerMessage::ItemQuantity { id: item, quantity: left }
        }];
        messages.push(ServerMessage::StoreList(stand_lines(world, id.0, &name)));
        messages.extend(Self::stand_sheet(world, id, false));
        Self::stand_save(world);
        Reply { messages, close: false }
    }

    /// `EMO-<object>|<quantity>` in the own stand: takes the quantity (no more than the stand has) back to the bag.
    pub(super) fn stand_take(&mut self, item: u32, quantity: u32, world: &mut World) -> Reply {
        let (Some(StandUse::Own), Some(id)) = (self.stand, self.selected) else { return Reply::default() };
        let Some(name) = world.characters.get(id).map(|c| c.name.clone()) else { return Reply::default() };
        let stand_owner = merchants::owner(&name);
        let Some(object) = world.inventories.of(&stand_owner).into_iter().find(|i| i.id == item) else {
            return Reply::default();
        };
        let moved = quantity.min(object.quantity);
        if moved == 0 {
            return Reply::default();
        }
        let Some(left) = world.inventories.take(&stand_owner, item, moved) else { return Reply::default() };
        if left == 0 {
            world.presence.merchants.remove_object(id.0, item);
        }
        let mut messages = Vec::new();
        messages.extend(give_to_bag(world, &name, object.model, &object.effects, moved));
        messages.push(ServerMessage::StoreList(stand_lines(world, id.0, &name)));
        messages.extend(Self::stand_sheet(world, id, false));
        Self::stand_save(world);
        Reply { messages, close: false }
    }

    /// `EB<object>|<quantity>` at the stand of a merchant: buys the quantity (no more than the stand has) at the price of
    /// the stand. Refused (`EBE`) for an object that is not on the stand or a quantity of none; nothing when the kamas do
    /// not cover it. The kamas go to the merchant. When the last object is bought, the merchant leaves the map and the
    /// window closes.
    pub(super) fn stand_buy(&mut self, object: u32, quantity: u32, world: &mut World) -> Reply {
        let (Some(StandUse::At(seller)), Some(id)) = (self.stand, self.selected) else { return Reply::default() };
        let refused = Reply { messages: vec![ServerMessage::BuyRefused], close: false };
        let Some(seller_name) = world.characters.get(CharacterId(seller)).map(|c| c.name.clone()) else {
            return refused;
        };
        let Some(me) = world.characters.get(id).map(|c| (c.name.clone(), c.kamas)) else { return refused };
        let stand_owner = merchants::owner(&seller_name);
        let (Some(price), Some(held)) = (
            world.presence.merchants.price(seller, object),
            world.inventories.of(&stand_owner).into_iter().find(|i| i.id == object),
        ) else {
            return refused;
        };
        if quantity == 0 {
            return refused;
        }
        let bought = quantity.min(held.quantity);
        let total = price.saturating_mul(u64::from(bought));
        if total > me.1 {
            return Reply::default();
        }
        let Some(left) = world.inventories.take(&stand_owner, object, bought) else { return refused };
        if left == 0 {
            world.presence.merchants.remove_object(seller, object);
        }
        if let Some(c) = world.characters.get_mut(id) {
            c.kamas -= total;
        }
        if let Some(c) = world.characters.get_mut(CharacterId(seller)) {
            c.kamas = c.kamas.saturating_add(total);
        }
        let mut messages = Vec::new();
        messages.extend(give_to_bag(world, &me.0, held.model, &held.effects, bought));
        messages.extend(Self::stand_sheet(world, id, true));
        messages.push(ServerMessage::StoreList(stand_lines(world, seller, &seller_name)));
        messages.push(ServerMessage::BuyAccepted);
        if world.inventories.of(&stand_owner).is_empty() {
            if let Some(gone) = world.presence.merchants.unplace(seller) {
                world.presence.send_to_map(gone.map, None, ServerMessage::MapActors(vec![ActorChange::Leave(seller)]));
            }
            self.stand = None;
            messages.push(ServerMessage::ExchangeEnded(String::new()));
        }
        Self::stand_save(world);
        Reply { messages, close: false }
    }

    /// `EV` in a stand window.
    pub(super) fn stand_leave(&mut self) -> Reply {
        self.stand = None;
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }

    /// Why the character cannot be left as a merchant here, as the message it hears; None when it can.
    fn merchant_refusal(&self, world: &World) -> Option<ServerMessage> {
        let (Some(id), Some((map, _))) = (self.selected, self.place) else { return Some(ServerMessage::Nothing) };
        let name = world.characters.get(id).map(|c| c.name.clone())?;
        if world.inventories.of(&merchants::owner(&name)).is_empty() {
            return Some(im_message(EMPTY_STAND, None));
        }
        if world.presence.merchants.is_banned(map) {
            return Some(im_message(MAP_FORBIDDEN, None));
        }
        let limit = merchants::limit_of(map);
        if world.presence.merchants.on_map(map).len() >= limit {
            return Some(im_message(MAP_FULL, Some(limit.to_string())));
        }
        None
    }

    /// `Eq`: asks what leaving the character as a merchant costs here (`Eq1|1|<tax>`). Nothing while a window is open or a
    /// fight is on; `Im123` for an empty stand and `Im125;<n>` when the map has all the merchants it takes.
    pub(super) fn merchant_tax(&mut self, world: &mut World) -> Reply {
        let Some(id) = self.selected else { return Reply::default() };
        if self.stand_busy(world) {
            return Reply::default();
        }
        if let Some(refusal) = self.merchant_refusal(world) {
            return Reply { messages: vec![refusal], close: false };
        }
        let Some(name) = world.characters.get(id).map(|c| c.name.clone()) else { return Reply::default() };
        let tax = world.presence.merchants.tax(id.0, &name, world.inventories);
        Reply { messages: vec![ServerMessage::MerchantTax(tax)], close: false }
    }

    /// `EQ`: pays the tax and leaves the character as a merchant on its cell, facing one of three directions. `Im176` when
    /// the kamas do not cover the tax. The character leaves the map as a player (`GM|-`) and shows as the merchant
    /// (`GM|~`) to the others; the connection closes.
    pub(super) fn merchant_confirm(&mut self, world: &mut World) -> Reply {
        let (Some(id), Some((map, cell))) = (self.selected, self.place) else { return Reply::default() };
        if self.stand_busy(world) {
            return Reply::default();
        }
        if let Some(refusal) = self.merchant_refusal(world) {
            return Reply { messages: vec![refusal], close: false };
        }
        let Some((name, kamas)) = world.characters.get(id).map(|c| (c.name.clone(), c.kamas)) else {
            return Reply::default();
        };
        let tax = world.presence.merchants.tax(id.0, &name, world.inventories);
        if kamas < tax {
            return Reply { messages: vec![im_message(NO_KAMAS_FOR_TAX, None)], close: false };
        }
        if let Some(c) = world.characters.get_mut(id) {
            c.kamas -= tax;
        }
        let at = Placed { map, cell, direction: u8::try_from(world.clock_ms % 3).unwrap_or(0) + 1 };
        world.presence.merchants.place(id.0, at);
        if let Some(conn) = self.link {
            world.presence.leave(conn);
        }
        if let Some(actor) = merchant_actors(world, map)
            .into_iter()
            .find(|a| matches!(a, ActorChange::Change(a) if a.id() == Some(id.0)))
        {
            world.presence.send_to_map(map, None, ServerMessage::MapActors(vec![actor]));
        }
        Self::stand_save(world);
        Reply { messages: Vec::new(), close: true }
    }

    /// The character plays again: it stops being a merchant and leaves the map as one (`GM|-`); its stand stays.
    pub(super) fn merchant_returns(&self, id: CharacterId, world: &mut World) {
        if let Some(gone) = world.presence.merchants.unplace(id.0) {
            world.presence.send_to_map(gone.map, None, ServerMessage::MapActors(vec![ActorChange::Leave(id.0)]));
            Self::stand_save(world);
        }
    }
}

/// The merchants standing on `map`, as the entries a character entering it sees.
pub(super) fn merchant_actors(world: &World, map: u32) -> Vec<ActorChange> {
    world
        .presence
        .merchants
        .on_map(map)
        .into_iter()
        .filter_map(|(character, at)| {
            let c = world.characters.get(CharacterId(character))?;
            Some(ActorChange::Change(merchants::actor(c.id.0, &c.name, figure(c).0, &c.colors, at)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;
    use std::sync::mpsc::Receiver;

    const BOW: i64 = 1;
    const BREEZE: i64 = 2;

    /// Bow and Breeze on map 1001, Bow with 3 of object model 9101 and 1 of model 9102 in the bag, both in a stand window of
    /// their own where it matters. The messages the two heard when they entered are thrown away.
    fn market_stalls() -> (Realm, Session, Session, Receiver<ServerMessage>, Receiver<ServerMessage>) {
        let (mut realm, a, b, rx_a, rx_b) = two_traders(0);
        realm.items = ItemTable::parse("9101:10:1:1:40::\n9102:10:1:1:100::\n").unwrap();
        realm.inventories.give("Bow", 9101, 3, "");
        realm.inventories.give("Bow", 9102, 1, "");
        heard(&rx_a);
        heard(&rx_b);
        (realm, a, b, rx_a, rx_b)
    }

    fn id_of(realm: &Realm, owner: &str, model: u32) -> u32 {
        realm.inventories.of(owner).into_iter().find(|i| i.model == model).map(|i| i.id).unwrap()
    }

    fn set_kamas(realm: &mut Realm, id: i64, kamas: u64) {
        realm.characters.get_mut(CharacterId(id)).unwrap().kamas = kamas;
    }

    #[test]
    fn the_own_stand_opens_empty_and_a_second_window_over_it_is_refused() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = market_stalls();
        assert_eq!(
            realm.handle(&mut a, "ER6|").messages,
            vec![ServerMessage::ExchangeStarted { kind: 6, target: None }, ServerMessage::StoreList(vec![])]
        );
        assert_eq!(realm.handle(&mut a, "ER6|"), Reply::default(), "one window");
        assert_eq!(realm.handle(&mut a, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert!(a.stand.is_none());
    }

    #[test]
    fn an_object_goes_to_the_stand_with_its_price_and_leaves_the_bag() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = market_stalls();
        let object = id_of(&realm, "Bow", 9101);
        realm.handle(&mut a, "ER6|");
        let put = realm.handle(&mut a, &format!("EMO+{object}|2|500")).messages;
        let on_stand = id_of(&realm, &merchants::owner("Bow"), 9101);
        assert_eq!(put[0], ServerMessage::ItemQuantity { id: object, quantity: 1 }, "one is left in the bag");
        assert_eq!(
            put[1],
            ServerMessage::StoreList(vec![StoreLine {
                id: on_stand,
                quantity: 2,
                model: 9101,
                effects: String::new(),
                price: 500
            }])
        );
        assert_eq!(realm.presence.merchants.price(BOW, on_stand), Some(500));
        let all = realm.handle(&mut a, &format!("EMO+{object}|9|450")).messages;
        assert_eq!(all[0], ServerMessage::ItemRemoved(object), "the quantity is cut to the bag, the object goes");
        let list = realm.inventories.of(&merchants::owner("Bow"));
        assert_eq!(list.len(), 1, "the same kind joins the object already on the stand");
        assert_eq!(list[0].quantity, 3);
        assert_eq!(realm.presence.merchants.price(BOW, list[0].id), Some(450), "the new price of the joined object");
    }

    #[test]
    fn a_price_of_none_a_worn_object_or_a_stranger_is_not_put_on_the_stand() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = market_stalls();
        let object = id_of(&realm, "Bow", 9101);
        realm.handle(&mut a, "ER6|");
        assert_eq!(realm.handle(&mut a, &format!("EMO+{object}|1|0")), Reply::default(), "no price");
        assert_eq!(realm.handle(&mut a, "EMO+9999|1|5"), Reply::default(), "not in the bag");
        realm.inventories.set_position("Bow", object, Some(1));
        assert_eq!(realm.handle(&mut a, &format!("EMO+{object}|1|5")), Reply::default(), "worn");
        assert!(realm.inventories.of(&merchants::owner("Bow")).is_empty());
    }

    #[test]
    fn the_object_on_the_stand_changes_price_without_moving_and_comes_back_to_the_bag() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = market_stalls();
        let object = id_of(&realm, "Bow", 9102);
        realm.handle(&mut a, "ER6|");
        realm.handle(&mut a, &format!("EMO+{object}|1|100"));
        let on_stand = id_of(&realm, &merchants::owner("Bow"), 9102);
        let repriced = realm.handle(&mut a, &format!("EMO+{on_stand}|1|80")).messages;
        assert!(matches!(&repriced[..], [ServerMessage::StoreList(l)] if l[0].price == 80));
        let back = realm.handle(&mut a, &format!("EMO-{on_stand}|5")).messages;
        assert!(
            matches!(&back[0], ServerMessage::ItemsAdded(v) if v[0].model == 9102 && v[0].quantity == 1),
            "{back:?}"
        );
        assert_eq!(back[1], ServerMessage::StoreList(vec![]));
        assert!(realm.inventories.of(&merchants::owner("Bow")).is_empty());
        assert_eq!(realm.presence.merchants.price(BOW, on_stand), None, "the price goes with the object");
        assert_eq!(realm.handle(&mut a, &format!("EMO-{on_stand}|1")), Reply::default(), "nothing left to take");
    }

    #[test]
    fn taking_back_part_of_a_kind_joins_the_object_of_the_bag() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = market_stalls();
        let object = id_of(&realm, "Bow", 9101);
        realm.handle(&mut a, "ER6|");
        realm.handle(&mut a, &format!("EMO+{object}|3|10"));
        let on_stand = id_of(&realm, &merchants::owner("Bow"), 9101);
        realm.inventories.give("Bow", 9101, 5, "");
        let back = realm.handle(&mut a, &format!("EMO-{on_stand}|1")).messages;
        assert!(matches!(&back[0], ServerMessage::ItemQuantity { quantity: 6, .. }), "{back:?}");
        assert!(matches!(&back[1], ServerMessage::StoreList(l) if l[0].quantity == 2));
    }

    #[test]
    fn the_tax_is_a_thousandth_of_the_stand_and_an_empty_stand_or_a_full_map_is_told() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = market_stalls();
        assert_eq!(realm.handle(&mut a, "Eq").messages, vec![im_message("123", None)], "nothing on the stand");
        let object = id_of(&realm, "Bow", 9101);
        realm.handle(&mut a, "ER6|");
        realm.handle(&mut a, &format!("EMO+{object}|3|5000"));
        assert_eq!(realm.handle(&mut a, "Eq"), Reply::default(), "the stand window is open");
        realm.handle(&mut a, "EV");
        assert_eq!(realm.handle(&mut a, "Eq").messages, vec![ServerMessage::MerchantTax(15)], "15000 / 1000");
        for n in 0..6i64 {
            realm.presence.merchants.place(100 + n, Placed { map: 1001, cell: 300 + n as i32, direction: 1 });
        }
        assert_eq!(realm.handle(&mut a, "Eq").messages, vec![im_message("125", Some("6".into()))]);
        assert_eq!(realm.handle(&mut a, "EQ").messages, vec![im_message("125", Some("6".into()))]);
    }

    #[test]
    fn a_map_that_forbids_merchants_refuses_the_tax_and_the_leaving() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = market_stalls();
        let object = id_of(&realm, "Bow", 9101);
        realm.handle(&mut a, "ER6|");
        realm.handle(&mut a, &format!("EMO+{object}|3|5000"));
        realm.handle(&mut a, "EV");
        realm.presence.merchants = std::mem::take(&mut realm.presence.merchants).with_banned("1001\n").unwrap();
        assert_eq!(realm.handle(&mut a, "Eq").messages, vec![im_message("113", None)]);
        assert_eq!(realm.handle(&mut a, "EQ").messages, vec![im_message("113", None)]);
        assert!(realm.presence.merchants.on_map(1001).is_empty());
    }

    #[test]
    fn without_kamas_for_the_tax_the_character_stays() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = market_stalls();
        let object = id_of(&realm, "Bow", 9101);
        realm.handle(&mut a, "ER6|");
        realm.handle(&mut a, &format!("EMO+{object}|3|5000"));
        realm.handle(&mut a, "EV");
        set_kamas(&mut realm, BOW, 14);
        assert_eq!(realm.handle(&mut a, "EQ").messages, vec![im_message("176", None)]);
        assert!(realm.presence.merchants.placed(BOW).is_none());
        assert_eq!(realm.characters.get(CharacterId(BOW)).unwrap().kamas, 14, "nothing was taken");
    }

    #[test]
    fn paying_the_tax_leaves_the_character_as_a_merchant_that_the_map_sees_and_the_connection_closes() {
        let (mut realm, mut a, mut b, rx_a, rx_b) = market_stalls();
        let object = id_of(&realm, "Bow", 9101);
        realm.handle(&mut a, "ER6|");
        realm.handle(&mut a, &format!("EMO+{object}|3|5000"));
        realm.handle(&mut a, "EV");
        set_kamas(&mut realm, BOW, 100);
        let done = realm.handle(&mut a, "EQ");
        assert!(done.close, "the connection closes");
        assert_eq!(realm.characters.get(CharacterId(BOW)).unwrap().kamas, 85, "the tax of 15 was paid");
        let at = realm.presence.merchants.placed(BOW).unwrap();
        assert_eq!(at.map, 1001);
        assert!((1..=3).contains(&at.direction));
        let heard_by_breeze = heard(&rx_b);
        assert_eq!(heard_by_breeze[0], ServerMessage::MapActors(vec![ActorChange::Leave(BOW)]), "gone as a player");
        let ServerMessage::MapActors(shown) = &heard_by_breeze[1] else { panic!("{heard_by_breeze:?}") };
        let ActorChange::Change(actor) = &shown[0] else { panic!("{shown:?}") };
        assert_eq!((actor.id(), actor.name()), (Some(BOW), "Bow"));
        assert_eq!(actor.kind(), Some(retro_protocol::map::ActorKind::Merchant));
        assert!(heard(&rx_a).is_empty(), "nothing is sent to the connection that closes");
        // a character that enters the map sees it, and a connection of the map can open its stand
        let entry = realm.handle(&mut b, "GI").messages;
        let ServerMessage::MapActors(changes) = &entry[0] else { panic!("{entry:?}") };
        assert!(changes.iter().any(|c| matches!(c, ActorChange::Change(a) if a.id() == Some(BOW))));
    }

    #[test]
    fn a_buyer_opens_the_stand_of_a_merchant_on_its_map_and_only_there() {
        let (mut realm, mut a, mut b, _rx_a, rx_b) = market_stalls();
        let object = id_of(&realm, "Bow", 9101);
        assert_eq!(realm.handle(&mut b, &format!("ER4|{BOW}")), Reply::default(), "not a merchant yet");
        realm.handle(&mut a, "ER6|");
        realm.handle(&mut a, &format!("EMO+{object}|3|40"));
        realm.handle(&mut a, "EV");
        realm.handle(&mut a, "EQ");
        heard(&rx_b);
        let opened = realm.handle(&mut b, &format!("ER4|{BOW}")).messages;
        let on_stand = id_of(&realm, &merchants::owner("Bow"), 9101);
        assert_eq!(opened[0], ServerMessage::ExchangeStarted { kind: 4, target: Some(BOW) });
        assert_eq!(
            opened[1],
            ServerMessage::StoreList(vec![StoreLine {
                id: on_stand,
                quantity: 3,
                model: 9101,
                effects: String::new(),
                price: 40
            }])
        );
        assert_eq!(realm.handle(&mut b, &format!("ER4|{BOW}")), Reply::default(), "one window");
        realm.handle(&mut b, "EV");
        realm.presence.merchants.place(BOW, Placed { map: 1002, cell: 200, direction: 1 });
        assert_eq!(realm.handle(&mut b, &format!("ER4|{BOW}")), Reply::default(), "another map");
        realm.presence.merchants.place(BOW, Placed { map: 1001, cell: 200, direction: 1 });
        assert_eq!(realm.handle(&mut b, &format!("ER4|{BREEZE}")), Reply::default(), "oneself");
    }

    /// A merchant Bow with 3 of 9101 at 40 each, and Breeze in front of its stand with `kamas`.
    fn at_the_stand(kamas: u64) -> (Realm, Session, Receiver<ServerMessage>, u32) {
        let (mut realm, mut a, mut b, _rx_a, rx_b) = market_stalls();
        let object = id_of(&realm, "Bow", 9101);
        realm.handle(&mut a, "ER6|");
        realm.handle(&mut a, &format!("EMO+{object}|3|40"));
        realm.handle(&mut a, "EV");
        realm.handle(&mut a, "EQ");
        set_kamas(&mut realm, BREEZE, kamas);
        realm.handle(&mut b, &format!("ER4|{BOW}"));
        heard(&rx_b);
        let on_stand = id_of(&realm, &merchants::owner("Bow"), 9101);
        (realm, b, rx_b, on_stand)
    }

    #[test]
    fn buying_moves_the_object_and_the_kamas_and_the_merchant_stays_while_it_has_something() {
        let (mut realm, mut b, _rx, on_stand) = at_the_stand(500);
        let bought = realm.handle(&mut b, &format!("EB{on_stand}|2")).messages;
        assert!(
            matches!(&bought[0], ServerMessage::ItemsAdded(v) if v[0].model == 9101 && v[0].quantity == 2),
            "{bought:?}"
        );
        assert!(matches!(&bought[1], ServerMessage::Stats(_)));
        assert!(matches!(&bought[2], ServerMessage::Pods { .. }));
        assert!(matches!(&bought[3], ServerMessage::StoreList(l) if l.len() == 1 && l[0].quantity == 1));
        assert_eq!(bought[4], ServerMessage::BuyAccepted);
        assert_eq!(realm.characters.get(CharacterId(BREEZE)).unwrap().kamas, 420);
        assert_eq!(realm.characters.get(CharacterId(BOW)).unwrap().kamas, 80, "the merchant got the 80");
        assert!(realm.presence.merchants.placed(BOW).is_some());
        assert!(b.stand.is_some());
    }

    #[test]
    fn a_buyer_with_too_little_gets_nothing_and_a_bad_object_or_quantity_is_refused() {
        let (mut realm, mut b, _rx, on_stand) = at_the_stand(70);
        assert_eq!(realm.handle(&mut b, &format!("EB{on_stand}|2")), Reply::default(), "80 are needed");
        assert_eq!(realm.handle(&mut b, "EB9999|1").messages, vec![ServerMessage::BuyRefused]);
        assert_eq!(realm.handle(&mut b, &format!("EB{on_stand}|0")).messages, vec![ServerMessage::BuyRefused]);
        assert_eq!(realm.characters.get(CharacterId(BREEZE)).unwrap().kamas, 70);
        assert_eq!(realm.inventories.of(&merchants::owner("Bow"))[0].quantity, 3);
        let clipped = realm.handle(&mut b, &format!("EB{on_stand}|9")).messages;
        assert_eq!(clipped, Reply::default().messages, "a quantity above the stock is cut to it, and 120 are needed");
    }

    #[test]
    fn buying_the_last_one_takes_the_merchant_off_the_map_and_closes_the_window() {
        let (mut realm, mut b, rx_b, on_stand) = at_the_stand(500);
        let bought = realm.handle(&mut b, &format!("EB{on_stand}|9")).messages;
        assert_eq!(bought.last(), Some(&ServerMessage::ExchangeEnded(String::new())));
        assert!(matches!(&bought[3], ServerMessage::StoreList(l) if l.is_empty()));
        assert!(realm.presence.merchants.placed(BOW).is_none());
        assert!(realm.presence.merchants.stand(BOW).is_none_or(|s| s.prices.is_empty()));
        assert!(b.stand.is_none());
        assert_eq!(heard(&rx_b), vec![ServerMessage::MapActors(vec![ActorChange::Leave(BOW)])]);
        assert_eq!(realm.characters.get(CharacterId(BOW)).unwrap().kamas, 120);
        assert_eq!(realm.handle(&mut b, &format!("EB{on_stand}|1")), Reply::default(), "the window is closed");
    }

    #[test]
    fn the_merchant_that_plays_again_leaves_the_map_as_a_merchant_and_keeps_its_stand() {
        let (mut realm, mut b, rx_b, on_stand) = at_the_stand(500);
        realm.handle(&mut b, "EV");
        let mut back = Session::linked(SERVER, 9);
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(9, tx);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut back, &format!("AT{ticket}"));
        realm.handle(&mut back, &format!("AS{BOW}"));
        assert_eq!(heard(&rx_b), vec![ServerMessage::MapActors(vec![ActorChange::Leave(BOW)])]);
        assert!(realm.presence.merchants.placed(BOW).is_none());
        assert_eq!(realm.presence.merchants.price(BOW, on_stand), Some(40), "the stand is still there");
        assert_eq!(realm.inventories.of(&merchants::owner("Bow")).len(), 1);
    }
}
