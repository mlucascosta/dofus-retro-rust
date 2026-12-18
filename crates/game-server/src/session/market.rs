//! The markets in the session (spec 41 §32): opening the selling or the buying window on the map of a market, browsing
//! by category and by model, buying the cheapest lot of a line, putting a lot up for sale (with the tax) and taking it
//! back. The table and the listings are in `crate::markets`; the objects for sale stay in the inventory in the name of
//! the market.

use super::*;

use super::dialog::im_message;
use crate::bank::owner as bank_owner;
use crate::markets::{self, Listing};
use retro_protocol::market::{EXCHANGE_MARKET_SELL, LOT_SIZES};

/// The window of a market the character has open: the map of the market and which window it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MarketOpen {
    map: u32,
    sell: bool,
}

/// Who is in the window: the character, its bag, its account, and the market it stands in.
struct Who {
    id: CharacterId,
    bag: String,
    account: String,
    map: u32,
}

/// `Im172`: the lot could not be bought. `Im058`: the account has all the listings the market allows. `Im176`: the
/// kamas do not cover the tax. `Im183`: too much dishonor for a market. `Im068`: the lot was bought. `Im065`: told to
/// the seller.
const NOT_BOUGHT: &str = "172";
const TOO_MANY_LISTINGS: &str = "058";
const NO_KAMAS_FOR_TAX: &str = "176";
const TOO_DISHONORED: &str = "183";
const BOUGHT: &str = "068";
const SOLD: &str = "065";

impl Session {
    fn market_who(&self, world: &World) -> Option<(Who, MarketOpen)> {
        let open = self.market?;
        let id = self.selected?;
        let c = world.characters.get(id)?;
        Some((Who { id, bag: c.name.clone(), account: c.account.clone(), map: open.map }, open))
    }

    fn market_save(&self, world: &World) {
        crate::persist::save(world);
        crate::persist::save_markets(world);
        crate::persist::save_sales(world);
    }

    /// The objects of the listings that stayed past their hours go to the bank of their seller (the account).
    pub(super) fn market_expire(world: &mut World) {
        let now = world.now;
        let gone = world.presence.markets.expired(now);
        if gone.is_empty() {
            return;
        }
        for l in &gone {
            let vault = bank_owner(&l.seller);
            if world.inventories.take(&markets::owner(l.market), l.object, l.quantity()).is_some() {
                world.inventories.add(&vault, l.model, l.quantity(), &l.effects);
            }
        }
    }

    /// `ER10|` (selling) / `ER11|` (buying): opens the market of the map the character stands on. Nothing when the map
    /// has no market or the character is busy; `Im183` when it has too much dishonor.
    pub(super) fn market_open(&mut self, kind: u8, world: &mut World) -> Reply {
        let (Some(id), Some((map, _))) = (self.selected, self.place) else { return Reply::default() };
        let busy = self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.stand.is_some()
            || self.craft.is_some()
            || self.bank
            || self.stable
            || self.collecting.is_some()
            || self.house.chest.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn));
        if busy {
            return Reply::default();
        }
        let Some(c) = world.characters.get(id) else { return Reply::default() };
        if c.standing.dishonor >= markets::DISHONOR_LIMIT {
            return Reply { messages: vec![im_message(TOO_DISHONORED, None)], close: false };
        }
        let account = c.account.clone();
        if world.presence.markets.market(map).is_none() {
            return Reply::default();
        }
        Self::market_expire(world);
        let Some(info) = world.presence.markets.market(map).map(markets::Market::info) else { return Reply::default() };
        let sell = kind == EXCHANGE_MARKET_SELL;
        self.market = Some(MarketOpen { map, sell });
        let mut messages = vec![ServerMessage::MarketOpened { kind, info }];
        if sell {
            messages.push(ServerMessage::MarketMine(Self::market_entries(&account, map, world)));
        }
        self.market_save(world);
        Reply { messages, close: false }
    }

    fn market_entries(account: &str, map: u32, world: &World) -> Vec<retro_protocol::market::MarketListingEntry> {
        let markets = &world.presence.markets;
        markets.mine(map, account).into_iter().map(|l| markets.entry(l)).collect()
    }

    /// `EV` in a market window.
    pub(super) fn market_leave(&mut self) -> Reply {
        self.market = None;
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }

    /// `EHT<category>`: the models of the category that have a listing.
    pub(super) fn market_category(&mut self, category: u32, world: &World) -> Reply {
        let Some((who, open)) = self.market_who(world) else { return Reply::default() };
        if open.sell {
            return Reply::default();
        }
        let kind = |model: u32| world.items.get(model).map(|m| m.kind);
        let models = world.presence.markets.models_in(who.map, category, kind);
        Reply { messages: vec![ServerMessage::MarketCategory { category, models }], close: false }
    }

    fn market_lines_message(&self, model: u32, map: u32, world: &World) -> ServerMessage {
        ServerMessage::MarketLines { model, lines: world.presence.markets.lines_of(map, model) }
    }

    /// `EHl<model>`: the lines of the model with the lowest price of each lot.
    pub(super) fn market_lines(&mut self, model: u32, world: &World) -> Reply {
        let Some((who, open)) = self.market_who(world) else { return Reply::default() };
        if open.sell {
            return Reply::default();
        }
        Reply { messages: vec![self.market_lines_message(model, who.map, world)], close: false }
    }

    /// `EHP<model>`: the average price of the model.
    pub(super) fn market_average(&mut self, model: u32, world: &World) -> Reply {
        let Some((_, open)) = self.market_who(world) else { return Reply::default() };
        if open.sell || world.items.get(model).is_none() {
            return Reply::default();
        }
        let price = world.presence.markets.average(model);
        Reply { messages: vec![ServerMessage::MarketAverage { model, price }], close: false }
    }

    /// `EHS<category>|<model>`: `EHS` when the category has nothing for sale; else `EHSK`, the models of the category,
    /// the average price and the lines of the model.
    pub(super) fn market_search(&mut self, category: u32, model: u32, world: &World) -> Reply {
        let Some((who, open)) = self.market_who(world) else { return Reply::default() };
        if open.sell {
            return Reply::default();
        }
        let kind = |m: u32| world.items.get(m).map(|x| x.kind);
        let models = world.presence.markets.models_in(who.map, category, kind);
        if models.is_empty() {
            return Reply { messages: vec![ServerMessage::MarketSearch(false)], close: false };
        }
        let mut messages = vec![ServerMessage::MarketSearch(true), ServerMessage::MarketCategory { category, models }];
        if world.items.get(model).is_some() {
            messages.push(ServerMessage::MarketAverage { model, price: world.presence.markets.average(model) });
        }
        messages.push(self.market_lines_message(model, who.map, world));
        Reply { messages, close: false }
    }

    /// Tells the account that sold a lot that it was bought (`Im065`), to each of its characters in the game.
    fn market_tell_seller(listing: &Listing, world: &World) {
        let text = format!("{}~{}~{}~1", listing.price, listing.model, listing.model);
        for (conn, id, ..) in world.presence.playing() {
            if world.characters.get(id).is_some_and(|c| c.account == listing.seller) {
                world.presence.send_to(conn, im_message(SOLD, Some(text.clone())));
            }
        }
    }

    /// `EHB<line>|<lot>|<price>`: buys the cheapest lot of the line for the price the client saw. Refused (`Im172`) when
    /// the lot is not there at that price, the lot size is none of the three, or the kamas do not cover it. Bought: the
    /// price goes to the bank of the seller, the objects to the bag, and the line is shown again with its new prices.
    pub(super) fn market_buy(&mut self, line: u32, lot: u8, price: u64, world: &mut World) -> Reply {
        let Some((who, open)) = self.market_who(world) else { return Reply::default() };
        if open.sell {
            return Reply::default();
        }
        let refused = Reply { messages: vec![im_message(NOT_BOUGHT, None)], close: false };
        let Some(lot) = lot.checked_sub(1).filter(|l| *l <= 2) else { return refused };
        let Some(listing) = world.presence.markets.cheapest(who.map, line, lot).filter(|l| l.price == price).cloned()
        else {
            return refused;
        };
        if world.characters.get(who.id).is_none_or(|c| c.kamas < price) {
            return refused;
        }
        let market_owner = markets::owner(who.map);
        let quantity = listing.quantity();
        if world.inventories.take(&market_owner, listing.object, quantity).is_none() {
            return refused;
        }
        if let Some(c) = world.characters.get_mut(who.id) {
            c.kamas -= price;
        }
        {
            let mut banks = world.banks.lock().unwrap_or_else(|p| p.into_inner());
            let held = banks.get(&listing.seller);
            banks.set(&listing.seller, held.saturating_add(i64::try_from(price).unwrap_or(i64::MAX)));
        }
        world.presence.markets.remove(listing.id);
        world.presence.markets.record_sale(listing.model, quantity, price);
        Self::market_tell_seller(&listing, world);
        let before = world.inventories.next_id();
        let got = world.inventories.add(&who.bag, listing.model, quantity, &listing.effects);
        let received: Vec<CarriedItem> =
            world.inventories.of(&who.bag).into_iter().filter(|o| o.id == got || o.id >= before).collect();
        let mut messages = vec![ServerMessage::ItemsAdded(received), ServerMessage::MarketLineDel(line)];
        if let Some(rest) = world.presence.markets.line(who.map, line) {
            messages.push(ServerMessage::MarketLineAdd(rest));
        }
        if let Some(c) = world.characters.get(who.id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        messages.push(im_message(BOUGHT, None));
        self.market_save(world);
        Reply { messages, close: false }
    }

    /// `EMO+<object>|<lot>|<price>`: puts a lot (1, 10 or 100 objects) of an object of the bag up for sale. Nothing
    /// happens when the object is not in the bag or does not hold the lot, or the price is none. `Im058` when the
    /// account has all its listings; `Im176` when the kamas do not pay the tax. Put up: the tax is paid, the objects
    /// leave the bag, and the window shows the listing and the list of the account.
    pub(super) fn market_put(&mut self, item: u32, lot: u8, price: u64, world: &mut World) -> Reply {
        let Some((who, open)) = self.market_who(world) else { return Reply::default() };
        if !open.sell || price == 0 {
            return Reply::default();
        }
        let Some(size) = lot.checked_sub(1).filter(|l| *l <= 2) else { return Reply::default() };
        let quantity = LOT_SIZES[usize::from(size)];
        let Some(object) = world.inventories.of(&who.bag).into_iter().find(|o| o.id == item && o.position.is_none())
        else {
            return Reply::default();
        };
        if object.quantity < quantity {
            return Reply::default();
        }
        let Some(market) = world.presence.markets.market(who.map).cloned() else { return Reply::default() };
        if world.presence.markets.count_of(who.map, &who.account) >= market.max_listings as usize {
            return Reply { messages: vec![im_message(TOO_MANY_LISTINGS, None)], close: false };
        }
        let fee = market.fee(price);
        if world.characters.get(who.id).is_none_or(|c| c.kamas < fee) {
            return Reply { messages: vec![im_message(NO_KAMAS_FOR_TAX, None)], close: false };
        }
        let left = world.inventories.take(&who.bag, item, quantity).unwrap_or(0);
        if let Some(c) = world.characters.get_mut(who.id) {
            c.kamas -= fee;
        }
        let stored = world.inventories.give(&markets::owner(who.map), object.model, quantity, &object.effects);
        let now = world.now;
        let number =
            world.presence.markets.put(who.map, &who.account, price, size, stored, object.model, &object.effects, now);
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(item)
        } else {
            ServerMessage::ItemQuantity { id: item, quantity: left }
        }];
        if let Some(c) = world.characters.get(who.id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
            messages.push(pods_of(c, world.items, world.inventories));
        }
        if let Some(l) = world.presence.markets.get(number) {
            let text = world.presence.markets.entry(l).write_move();
            messages.push(ServerMessage::MarketMoved { add: true, text });
        }
        messages.push(ServerMessage::MarketMine(Self::market_entries(&who.account, who.map, world)));
        self.market_save(world);
        Reply { messages, close: false }
    }

    /// `EMO-<listing>|<count>`: takes a listing of the account off the market and its objects back to the bag. Nothing
    /// happens for a listing of another account, or a count of none.
    pub(super) fn market_take(&mut self, listing: u32, count: u32, world: &mut World) -> Reply {
        let Some((who, open)) = self.market_who(world) else { return Reply::default() };
        if !open.sell || count == 0 {
            return Reply::default();
        }
        let Some(found) =
            world.presence.markets.get(listing).filter(|l| l.market == who.map && l.seller == who.account)
        else {
            return Reply::default();
        };
        let found = found.clone();
        let quantity = found.quantity();
        if world.inventories.take(&markets::owner(who.map), found.object, quantity).is_none() {
            return Reply::default();
        }
        world.presence.markets.remove(listing);
        let before = world.inventories.next_id();
        let got = world.inventories.add(&who.bag, found.model, quantity, &found.effects);
        let received: Vec<CarriedItem> =
            world.inventories.of(&who.bag).into_iter().filter(|o| o.id == got || o.id >= before).collect();
        let mut messages = vec![ServerMessage::ItemsAdded(received)];
        if let Some(c) = world.characters.get(who.id) {
            messages.push(pods_of(c, world.items, world.inventories));
        }
        messages.push(ServerMessage::MarketMoved { add: false, text: listing.to_string() });
        self.market_save(world);
        Reply { messages, close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::items::ItemTable;
    use crate::markets::Markets;
    use crate::session::test_support::*;
    use retro_protocol::market::{MarketLine, MarketListingEntry};

    const INFO: &str = "1,10,100;10;10.0;2000;2;-1;24";

    /// Bow (account `conta`, character 1) sells and Breeze (account `outra`, character 2) buys, both on map 1001, where
    /// a market of type 10 with a 10% tax lets two listings for each account. Bow has 1000 kamas. Model 9101 is of type 10.
    fn market_realm() -> (Realm, Session, Session, std::sync::mpsc::Receiver<ServerMessage>) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\noutra:Breeze:2:0:5:-1:-1:-1\n");
        realm.presence.markets = Markets::parse("1001:10:10:2000:2:24\n").unwrap();
        realm.items = ItemTable::parse("9101:10:1:1:40::\n9102:11:1:1:100::\n").unwrap();
        let (tx1, rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut bow = Session::linked(SERVER, 1);
        let ticket = realm.ticket("conta", SERVER);
        for line in [format!("AT{ticket}"), "AS1".into(), "GC1".into(), "GI".into()] {
            realm.handle(&mut bow, &line);
        }
        let mut breeze = Session::linked(SERVER, 2);
        let ticket = realm.ticket("outra", SERVER);
        for line in [format!("AT{ticket}"), "AS2".into(), "GC1".into(), "GI".into()] {
            realm.handle(&mut breeze, &line);
        }
        heard(&rx1);
        heard(&rx2);
        kamas(&mut realm, "Bow", 1000);
        (realm, bow, breeze, rx1)
    }

    fn kamas(realm: &mut Realm, name: &str, kamas: u64) {
        let id = realm.characters.named(name).unwrap().id;
        realm.characters.get_mut(id).unwrap().kamas = kamas;
    }

    fn kamas_of(realm: &Realm, name: &str) -> u64 {
        realm.characters.named(name).unwrap().kamas
    }

    fn info(code: &str) -> ServerMessage {
        im_message(code, None)
    }

    /// Bow puts `quantity` of model 9101 up at `price` (lot 1, 2 or 3) and the answer is returned.
    fn put(realm: &mut Realm, s: &mut Session, quantity: u32, lot: u8, price: u64) -> Vec<ServerMessage> {
        let object = realm.inventories.give("Bow", 9101, quantity, "7e#1");
        realm.handle(s, &format!("EMO+{object}|{lot}|{price}")).messages
    }

    #[test]
    fn the_selling_window_opens_on_a_market_map_with_the_list_of_the_account() {
        let (mut realm, mut bow, _, _) = market_realm();
        kamas(&mut realm, "Bow", 100);
        assert_eq!(
            realm.handle(&mut bow, "ER10|").messages,
            vec![ServerMessage::MarketOpened { kind: 10, info: INFO.into() }, ServerMessage::MarketMine(vec![])]
        );
        assert_eq!(realm.handle(&mut bow, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        let sold = put(&mut realm, &mut bow, 1, 1, 100);
        assert!(sold.is_empty(), "the window is closed: {sold:?}");
    }

    #[test]
    fn the_buying_window_opens_without_a_list_and_a_map_without_market_does_nothing() {
        let (mut realm, mut bow, _, _) = market_realm();
        assert_eq!(
            realm.handle(&mut bow, "ER11|").messages,
            vec![ServerMessage::MarketOpened { kind: 11, info: INFO.into() }]
        );
        realm.presence.markets = Markets::default();
        realm.handle(&mut bow, "EV");
        assert!(realm.handle(&mut bow, "ER11|").messages.is_empty(), "no market here");
    }

    #[test]
    fn a_character_with_dishonor_cannot_open_a_market() {
        let (mut realm, mut bow, _, _) = market_realm();
        let id = realm.characters.named("Bow").unwrap().id;
        realm.characters.get_mut(id).unwrap().standing.dishonor = 5;
        assert_eq!(realm.handle(&mut bow, "ER10|").messages, vec![info("183")]);
        realm.characters.get_mut(id).unwrap().standing.dishonor = 4;
        assert!(!realm.handle(&mut bow, "ER10|").messages.is_empty());
    }

    #[test]
    fn a_busy_character_cannot_open_a_market() {
        let (mut realm, mut bow, _, _) = market_realm();
        bow.bank = true;
        assert!(realm.handle(&mut bow, "ER10|").messages.is_empty());
    }

    #[test]
    fn putting_a_lot_up_takes_the_tax_and_the_objects_and_lists_it() {
        let (mut realm, mut bow, _, _) = market_realm();
        kamas(&mut realm, "Bow", 100);
        realm.handle(&mut bow, "ER10|");
        let object = realm.inventories.give("Bow", 9101, 25, "7e#1");
        let answer = realm.handle(&mut bow, &format!("EMO+{object}|2|500")).messages;
        let entry =
            MarketListingEntry { id: 1, quantity: 10, model: 9101, effects: "7e#1".into(), price: 500, hours: 24 };
        assert!(
            matches!(&answer[..], [ServerMessage::ItemQuantity { quantity: 15, .. }, ServerMessage::Stats(_), ServerMessage::Pods { .. },
                ServerMessage::MarketMoved { add: true, text }, ServerMessage::MarketMine(mine)]
                if *text == entry.write_move() && *mine == vec![entry.clone()]),
            "{answer:?}"
        );
        assert_eq!(kamas_of(&realm, "Bow"), 50, "10% of 500");
        assert_eq!(realm.inventories.of("Bow")[0].quantity, 15);
        let kept = realm.inventories.of(&markets::owner(1001));
        assert_eq!((kept.len(), kept[0].model, kept[0].quantity), (1, 9101, 10));
    }

    #[test]
    fn a_whole_object_put_up_leaves_the_bag() {
        let (mut realm, mut bow, _, _) = market_realm();
        realm.handle(&mut bow, "ER10|");
        let answer = put(&mut realm, &mut bow, 1, 1, 5);
        assert!(matches!(answer[0], ServerMessage::ItemRemoved(_)), "{answer:?}");
        assert!(realm.inventories.of("Bow").is_empty());
    }

    #[test]
    fn a_lot_the_object_cannot_fill_a_worn_object_and_a_price_of_none_are_not_listed() {
        let (mut realm, mut bow, _, _) = market_realm();
        realm.handle(&mut bow, "ER10|");
        assert!(put(&mut realm, &mut bow, 9, 2, 100).is_empty(), "ten needed, nine held");
        assert!(put(&mut realm, &mut bow, 3, 1, 0).is_empty(), "no price");
        assert!(put(&mut realm, &mut bow, 3, 4, 10).is_empty(), "no such lot");
        let worn = realm.inventories.give("Bow", 9101, 1, "");
        realm.inventories.set_position("Bow", worn, Some(1));
        assert!(realm.handle(&mut bow, &format!("EMO+{worn}|1|10")).messages.is_empty(), "worn");
        assert!(realm.handle(&mut bow, "EMO+999|1|10").messages.is_empty(), "no such object");
        assert!(realm.presence.markets.get(1).is_none());
    }

    #[test]
    fn the_kamas_must_pay_the_tax_and_the_account_has_a_limit_of_listings() {
        let (mut realm, mut bow, _, _) = market_realm();
        kamas(&mut realm, "Bow", 49);
        realm.handle(&mut bow, "ER10|");
        assert_eq!(put(&mut realm, &mut bow, 1, 1, 500), vec![info("176")], "50 needed");
        assert_eq!(kamas_of(&realm, "Bow"), 49, "nothing was taken");
        assert!(realm.presence.markets.mine(1001, "conta").is_empty());
        put(&mut realm, &mut bow, 1, 1, 10);
        put(&mut realm, &mut bow, 1, 1, 10);
        assert_eq!(put(&mut realm, &mut bow, 1, 1, 10), vec![info("058")], "two listings at most");
        assert_eq!(realm.presence.markets.count_of(1001, "conta"), 2);
    }

    #[test]
    fn a_listing_taken_back_returns_the_objects_and_another_account_cannot_take_it() {
        let (mut realm, mut bow, mut breeze, _) = market_realm();
        realm.handle(&mut bow, "ER10|");
        put(&mut realm, &mut bow, 10, 2, 5);
        realm.handle(&mut breeze, "ER10|");
        assert!(realm.handle(&mut breeze, "EMO-1|1").messages.is_empty(), "not the seller");
        assert!(realm.handle(&mut bow, "EMO-1|0").messages.is_empty(), "no count");
        let back = realm.handle(&mut bow, "EMO-1|1").messages;
        assert!(
            matches!(&back[..], [ServerMessage::ItemsAdded(v), ServerMessage::Pods { .. }, ServerMessage::MarketMoved { add: false, text }]
                if v[0].quantity == 10 && v[0].model == 9101 && text == "1"),
            "{back:?}"
        );
        assert!(realm.presence.markets.get(1).is_none());
        assert!(realm.inventories.of(&markets::owner(1001)).is_empty());
        assert!(realm.handle(&mut bow, "EMO-1|1").messages.is_empty(), "already back");
    }

    #[test]
    fn the_buying_window_browses_by_category_by_model_and_by_search() {
        let (mut realm, mut bow, mut breeze, _) = market_realm();
        realm.handle(&mut bow, "ER10|");
        put(&mut realm, &mut bow, 1, 1, 80);
        realm.handle(&mut breeze, "ER11|");
        assert_eq!(
            realm.handle(&mut breeze, "EHT10").messages,
            vec![ServerMessage::MarketCategory { category: 10, models: vec![9101] }]
        );
        assert_eq!(
            realm.handle(&mut breeze, "EHT11").messages,
            vec![ServerMessage::MarketCategory { category: 11, models: vec![] }]
        );
        let line = MarketLine { line: 1, model: 9101, effects: "7e#1".into(), prices: [80, 0, 0] };
        assert_eq!(
            realm.handle(&mut breeze, "EHl9101").messages,
            vec![ServerMessage::MarketLines { model: 9101, lines: vec![line.clone()] }]
        );
        realm.presence.markets.record_sale(9101, 2, 90);
        assert_eq!(
            realm.handle(&mut breeze, "EHP9101").messages,
            vec![ServerMessage::MarketAverage { model: 9101, price: 45 }]
        );
        assert_eq!(
            realm.handle(&mut breeze, "EHS10|9101").messages,
            vec![
                ServerMessage::MarketSearch(true),
                ServerMessage::MarketCategory { category: 10, models: vec![9101] },
                ServerMessage::MarketAverage { model: 9101, price: 45 },
                ServerMessage::MarketLines { model: 9101, lines: vec![line] },
            ]
        );
        assert_eq!(realm.handle(&mut breeze, "EHS11|9102").messages, vec![ServerMessage::MarketSearch(false)]);
        assert!(realm.handle(&mut bow, "EHT10").messages.is_empty(), "the selling window does not browse");
    }

    #[test]
    fn buying_pays_the_seller_bank_moves_the_objects_and_shows_the_line_again() {
        let (mut realm, mut bow, mut breeze, _) = market_realm();
        realm.handle(&mut bow, "ER10|");
        put(&mut realm, &mut bow, 1, 1, 80);
        put(&mut realm, &mut bow, 1, 1, 60);
        kamas(&mut realm, "Breeze", 100);
        realm.handle(&mut breeze, "ER11|");
        let bought = realm.handle(&mut breeze, "EHB1|1|60").messages;
        let rest = MarketLine { line: 1, model: 9101, effects: "7e#1".into(), prices: [80, 0, 0] };
        assert!(
            matches!(&bought[..], [ServerMessage::ItemsAdded(v), ServerMessage::MarketLineDel(1), ServerMessage::MarketLineAdd(r),
                ServerMessage::Stats(_), ServerMessage::Pods { .. }, ServerMessage::Info { code, .. }]
                if v[0].model == 9101 && *r == rest && code == "068"),
            "{bought:?}"
        );
        assert_eq!(kamas_of(&realm, "Breeze"), 40);
        assert_eq!(realm.banks.lock().unwrap().get("conta"), 60, "the price is in the bank of the seller");
        assert_eq!(realm.inventories.of("Breeze").len(), 1);
        assert_eq!(realm.presence.markets.count_of(1001, "conta"), 1);
        assert_eq!(realm.presence.markets.average(9101), 60, "the sale counts for the average");
    }

    #[test]
    fn the_average_price_survives_a_restart() {
        let (mut realm, mut bow, mut breeze, _) = market_realm();
        let store = with_store(&mut realm);
        realm.handle(&mut bow, "ER10|");
        put(&mut realm, &mut bow, 1, 1, 60);
        kamas(&mut realm, "Breeze", 100);
        realm.handle(&mut breeze, "ER11|");
        realm.handle(&mut breeze, "EHB1|1|60");
        assert_eq!(realm.presence.markets.average(9101), 60);
        let loaded = crate::persist::testing::reload(&store);
        let back = Markets::parse("1001:10:10:2000:2:24\n").unwrap().with_sale_rows(&loaded.sales);
        assert_eq!(back.average(9101), 60, "the sale still counts after the restart");
    }

    #[test]
    fn the_last_lot_of_a_line_leaves_no_line_to_show() {
        let (mut realm, mut bow, mut breeze, _) = market_realm();
        realm.handle(&mut bow, "ER10|");
        put(&mut realm, &mut bow, 1, 1, 80);
        kamas(&mut realm, "Breeze", 80);
        realm.handle(&mut breeze, "ER11|");
        let bought = realm.handle(&mut breeze, "EHB1|1|80").messages;
        assert!(bought.contains(&ServerMessage::MarketLineDel(1)));
        assert!(!bought.iter().any(|m| matches!(m, ServerMessage::MarketLineAdd(_))), "{bought:?}");
        assert_eq!(kamas_of(&realm, "Breeze"), 0);
    }

    #[test]
    fn a_purchase_is_refused_for_a_wrong_price_a_wrong_lot_missing_kamas_or_the_selling_window() {
        let (mut realm, mut bow, mut breeze, _) = market_realm();
        realm.handle(&mut bow, "ER10|");
        put(&mut realm, &mut bow, 1, 1, 80);
        kamas(&mut realm, "Breeze", 79);
        realm.handle(&mut breeze, "ER11|");
        assert_eq!(realm.handle(&mut breeze, "EHB1|1|80").messages, vec![info("172")], "79 kamas");
        kamas(&mut realm, "Breeze", 500);
        assert_eq!(realm.handle(&mut breeze, "EHB1|1|79").messages, vec![info("172")], "the price changed");
        assert_eq!(realm.handle(&mut breeze, "EHB1|2|80").messages, vec![info("172")], "no lot of ten");
        assert_eq!(realm.handle(&mut breeze, "EHB1|0|80").messages, vec![info("172")], "no such lot");
        assert_eq!(realm.handle(&mut breeze, "EHB9|1|80").messages, vec![info("172")], "no such line");
        assert!(realm.handle(&mut bow, "EHB1|1|80").messages.is_empty(), "the selling window does not buy");
        assert_eq!(kamas_of(&realm, "Breeze"), 500);
        assert_eq!(realm.presence.markets.count_of(1001, "conta"), 1);
        assert!(realm.inventories.of("Breeze").is_empty());
    }

    #[test]
    fn the_seller_in_the_game_is_told_of_the_sale() {
        let (mut realm, mut bow, mut breeze, rx) = market_realm();
        realm.handle(&mut bow, "ER10|");
        put(&mut realm, &mut bow, 1, 1, 80);
        kamas(&mut realm, "Breeze", 80);
        realm.handle(&mut breeze, "ER11|");
        heard(&rx);
        realm.handle(&mut breeze, "EHB1|1|80");
        assert_eq!(heard(&rx), vec![im_message("065", Some("80~9101~9101~1".into()))]);
    }

    #[test]
    fn listings_past_their_hours_go_to_the_bank_of_the_seller_when_a_market_opens() {
        let (mut realm, mut bow, mut breeze, _) = market_realm();
        realm.handle(&mut bow, "ER10|");
        put(&mut realm, &mut bow, 3, 1, 80);
        realm.handle(&mut bow, "EV");
        realm.now = 24 * 3600 - 1;
        realm.handle(&mut breeze, "ER11|");
        assert_eq!(realm.presence.markets.count_of(1001, "conta"), 1, "not yet");
        realm.handle(&mut breeze, "EV");
        realm.now = 24 * 3600;
        realm.handle(&mut breeze, "ER11|");
        assert_eq!(realm.presence.markets.count_of(1001, "conta"), 0);
        assert!(realm.inventories.of(&markets::owner(1001)).is_empty());
        let vault = realm.inventories.of(&crate::bank::owner("conta"));
        assert_eq!((vault.len(), vault[0].model, vault[0].quantity), (1, 9101, 1));
    }

    #[test]
    fn leaving_closes_the_window_and_the_commands_of_the_window_stop_answering() {
        let (mut realm, mut bow, mut breeze, _) = market_realm();
        realm.handle(&mut breeze, "ER11|");
        assert_eq!(realm.handle(&mut breeze, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert!(realm.handle(&mut breeze, "EHT10").messages.is_empty());
        assert!(realm.handle(&mut breeze, "EV").messages.is_empty(), "nothing open, nothing written");
        let _ = &mut bow;
    }
}
