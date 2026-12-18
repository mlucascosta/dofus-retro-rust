//! The markets (spec 41 §32): a market is a map where objects are put up for sale in lots of one, ten or a hundred, at a
//! price the seller fixes, and bought at the lowest price of a line (objects of one model with the same effects).
//!
//! Pure state. The table `mercados.txt` (data folder, outside the repository) gives one line per market:
//! `map:categories:tax:level:listings per account:hours`, the categories being item types separated by `,`. The
//! objects for sale stay in the inventory in the name of the market ([`owner`]); each listing keeps who sold it, the
//! price and the lot size. The session moves the objects and the kamas; this file keeps who sells what.

use retro_protocol::market::{MarketLine, MarketListingEntry, LOT_SIZES};
use std::collections::BTreeMap;
use std::path::Path;

/// The table file.
pub const FILE: &str = "mercados.txt";

/// The seconds an hour of selling time lasts.
const HOUR: u64 = 3600;

/// A character with this dishonor or more cannot use a market (`Im183`).
pub const DISHONOR_LIMIT: u32 = 5;

/// The name the objects for sale in the market of `map` are kept under in the inventory file.
pub fn owner(map: u32) -> String {
    format!("$market{map}")
}

/// One market of the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Market {
    pub map: u32,
    /// The item types it lists.
    pub categories: Vec<u32>,
    /// The tax, in percent of the price, paid when an object is put up for sale.
    pub tax: f32,
    pub level_max: u32,
    /// The most listings an account has in this market.
    pub max_listings: u32,
    /// The hours a listing lasts before it goes back to its seller.
    pub hours: u32,
}

impl Market {
    /// The `ECK` text: `1,10,100;<categories>;<tax>;<level>;<listings>;-1;<hours>`.
    pub fn info(&self) -> String {
        let cats: Vec<String> = self.categories.iter().map(u32::to_string).collect();
        format!(
            "1,10,100;{};{:.1};{};{};-1;{}",
            cats.join(","),
            self.tax,
            self.level_max,
            self.max_listings,
            self.hours
        )
    }

    /// The tax of a price, as the game rounds it (down).
    pub fn fee(&self, price: u64) -> u64 {
        (price as f32 * (self.tax / 100.0)) as u64
    }
}

/// One object for sale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub id: u32,
    pub market: u32,
    /// The account that gets the price and the object back.
    pub seller: String,
    pub price: u64,
    /// 0, 1 or 2: a lot of 1, 10 or 100.
    pub lot: u8,
    /// The object in the inventory, owned by the market.
    pub object: u32,
    pub model: u32,
    pub effects: String,
    pub since: u64,
}

impl Listing {
    /// How many objects the lot holds.
    pub fn quantity(&self) -> u32 {
        LOT_SIZES[usize::from(self.lot.min(2))]
    }
}

/// The markets of the table, what is for sale in them and the average price of each model.
#[derive(Debug, Default)]
pub struct Markets {
    table: BTreeMap<u32, Market>,
    listings: BTreeMap<u32, Listing>,
    next: u32,
    /// The number of the line of a (market, model, effects) and the lines counted in each market.
    lines: BTreeMap<(u32, u32, String), u32>,
    last_line: BTreeMap<u32, u32>,
    /// The units sold and the kamas paid for them, by model (the average price of `EHP`).
    sold: BTreeMap<u32, (u64, u64)>,
}

impl Markets {
    /// Reads the text; a bad line is refused with its number and so is a map with two lines.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut markets = Markets::default();
        for (n, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("{FILE} line {}: {what}", n + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 6 {
                return Err(bad("six fields expected"));
            }
            let num = |s: &str, name: &str| s.parse::<u32>().map_err(|_| bad(&format!("{name} is not a number")));
            let categories = f[1].split(',').map(|c| num(c, "category")).collect::<Result<Vec<u32>, String>>()?;
            let market = Market {
                map: num(f[0], "map")?,
                categories,
                tax: f[2].parse().map_err(|_| bad("tax is not a number"))?,
                level_max: num(f[3], "level")?,
                max_listings: num(f[4], "listings")?,
                hours: num(f[5], "hours")?,
            };
            if markets.table.insert(market.map, market).is_some() {
                return Err(bad("this map already has a market"));
            }
        }
        Ok(markets)
    }

    /// Reads `mercados.txt` of `dir`; without the folder or the file there are no markets.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// The table with the listings the store kept (a listing of a map with no market is left out).
    pub fn with_rows(mut self, rows: &[store::markets::ListingRow]) -> Self {
        let known: Vec<u32> = self.table.keys().copied().collect();
        for r in rows.iter().filter(|r| known.contains(&r.market)) {
            let listing = Listing {
                id: r.id,
                market: r.market,
                seller: r.seller.clone(),
                price: r.price,
                lot: r.lot,
                object: r.object,
                model: r.model,
                effects: r.effects.clone(),
                since: r.since,
            };
            self.next = self.next.max(r.id);
            self.line_of(r.market, r.model, &r.effects);
            self.listings.insert(r.id, listing);
        }
        self
    }

    /// The store rows: every listing.
    pub fn rows(&self) -> Vec<store::markets::ListingRow> {
        self.listings
            .values()
            .map(|l| store::markets::ListingRow {
                id: l.id,
                market: l.market,
                seller: l.seller.clone(),
                price: l.price,
                lot: l.lot,
                object: l.object,
                model: l.model,
                effects: l.effects.clone(),
                since: l.since,
            })
            .collect()
    }

    /// The market of the map.
    pub fn market(&self, map: u32) -> Option<&Market> {
        self.table.get(&map)
    }

    pub fn len(&self) -> usize {
        self.table.len()
    }

    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }

    /// The number of the line of this model with these effects, counted from 1 in each market.
    fn line_of(&mut self, market: u32, model: u32, effects: &str) -> u32 {
        let key = (market, model, effects.to_owned());
        if let Some(line) = self.lines.get(&key) {
            return *line;
        }
        let line = self.last_line.entry(market).or_insert(0);
        *line += 1;
        let line = *line;
        self.lines.insert(key, line);
        line
    }

    /// Puts an object up for sale. The caller has checked the limits; returns the number of the listing.
    #[allow(clippy::too_many_arguments)]
    pub fn put(
        &mut self,
        market: u32,
        seller: &str,
        price: u64,
        lot: u8,
        object: u32,
        model: u32,
        effects: &str,
        now: u64,
    ) -> u32 {
        self.next += 1;
        let id = self.next;
        self.line_of(market, model, effects);
        self.listings.insert(
            id,
            Listing {
                id,
                market,
                seller: seller.to_owned(),
                price,
                lot,
                object,
                model,
                effects: effects.to_owned(),
                since: now,
            },
        );
        id
    }

    /// How many listings the account has in the market.
    pub fn count_of(&self, market: u32, seller: &str) -> usize {
        self.listings.values().filter(|l| l.market == market && l.seller == seller).count()
    }

    /// The listings of the account in the market, in the order they were made.
    pub fn mine(&self, market: u32, seller: &str) -> Vec<&Listing> {
        self.listings.values().filter(|l| l.market == market && l.seller == seller).collect()
    }

    pub fn get(&self, id: u32) -> Option<&Listing> {
        self.listings.get(&id)
    }

    /// Takes a listing off the market (sold, taken back or expired).
    pub fn remove(&mut self, id: u32) -> Option<Listing> {
        self.listings.remove(&id)
    }

    /// The entry of `EL` and `EmK+` of a listing, with the hours the market gives.
    pub fn entry(&self, listing: &Listing) -> MarketListingEntry {
        let hours = self.table.get(&listing.market).map_or(0, |m| m.hours);
        MarketListingEntry {
            id: listing.id,
            quantity: listing.quantity(),
            model: listing.model,
            effects: listing.effects.clone(),
            price: listing.price,
            hours,
        }
    }

    /// The models of the category that have a listing in the market, in order. `kind` gives the item type of a model.
    pub fn models_in(&self, market: u32, category: u32, kind: impl Fn(u32) -> Option<u32>) -> Vec<u32> {
        let mut models: Vec<u32> = self
            .listings
            .values()
            .filter(|l| l.market == market && kind(l.model) == Some(category))
            .map(|l| l.model)
            .collect();
        models.sort_unstable();
        models.dedup();
        models
    }

    /// The line `line` of the market as it is now: the lowest price of each lot size (0: none). None when no listing
    /// is left in it.
    pub fn line(&self, market: u32, line: u32) -> Option<MarketLine> {
        let ((_, model, effects), _) = self.lines.iter().find(|((m, _, _), n)| *m == market && **n == line)?;
        let mut prices = [0u64; 3];
        let mut found = false;
        for l in self.listings.values().filter(|l| l.market == market && l.model == *model && l.effects == *effects) {
            let slot = &mut prices[usize::from(l.lot.min(2))];
            if *slot == 0 || l.price < *slot {
                *slot = l.price;
            }
            found = true;
        }
        found.then(|| MarketLine { line, model: *model, effects: effects.clone(), prices })
    }

    /// The lines of one model in the market, by number.
    pub fn lines_of(&self, market: u32, model: u32) -> Vec<MarketLine> {
        let mut numbers: Vec<u32> =
            self.lines.iter().filter(|((m, md, _), _)| *m == market && *md == model).map(|(_, n)| *n).collect();
        numbers.sort_unstable();
        numbers.into_iter().filter_map(|n| self.line(market, n)).collect()
    }

    /// The cheapest listing of a lot size in a line (the oldest one when prices tie).
    pub fn cheapest(&self, market: u32, line: u32, lot: u8) -> Option<&Listing> {
        let ((_, model, effects), _) = self.lines.iter().find(|((m, _, _), n)| *m == market && **n == line)?;
        self.listings
            .values()
            .filter(|l| l.market == market && l.model == *model && l.effects == *effects && l.lot == lot)
            .min_by_key(|l| (l.price, l.id))
    }

    /// A lot was sold: it counts for the average price of its model.
    pub fn record_sale(&mut self, model: u32, quantity: u32, price: u64) {
        let entry = self.sold.entry(model).or_insert((0, 0));
        entry.0 += u64::from(quantity);
        entry.1 += price;
    }

    /// The sales by model, for the store.
    pub fn sale_rows(&self) -> Vec<store::settings::SaleRow> {
        self.sold
            .iter()
            .map(|(model, (units, kamas))| store::settings::SaleRow { model: *model, units: *units, kamas: *kamas })
            .collect()
    }

    /// Takes the sales back from the rows the store kept.
    pub fn with_sale_rows(mut self, rows: &[store::settings::SaleRow]) -> Self {
        for r in rows {
            self.sold.insert(r.model, (r.units, r.kamas));
        }
        self
    }

    /// The average price of one unit of the model (0 when none was sold).
    pub fn average(&self, model: u32) -> u64 {
        self.sold.get(&model).map_or(0, |(units, kamas)| if *units == 0 { 0 } else { kamas / units })
    }

    /// Takes off and returns the listings that stayed in the market longer than its hours.
    pub fn expired(&mut self, now: u64) -> Vec<Listing> {
        let due: Vec<u32> = self
            .listings
            .values()
            .filter(|l| {
                let hours = self.table.get(&l.market).map_or(0, |m| u64::from(m.hours));
                l.since + hours * HOUR <= now
            })
            .map(|l| l.id)
            .collect();
        due.into_iter().filter_map(|id| self.listings.remove(&id)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "# comment\n7100:1,9:1:2000:2:24\n7200:5:5:35:200:720\n";

    fn markets() -> Markets {
        Markets::parse(TABLE).unwrap()
    }

    #[test]
    fn the_table_gives_the_info_text_of_each_market_and_refuses_bad_lines() {
        let m = markets();
        assert_eq!(m.len(), 2);
        assert_eq!(m.market(7100).unwrap().info(), "1,10,100;1,9;1.0;2000;2;-1;24");
        assert_eq!(m.market(7200).unwrap().info(), "1,10,100;5;5.0;35;200;-1;720");
        assert!(m.market(1).is_none());
        assert!(Markets::parse("7100:1:1:2000:2\n").unwrap_err().contains("six fields"));
        assert!(Markets::parse("7100:x:1:2000:2:24\n").unwrap_err().contains("category"));
        assert!(Markets::parse("7100:1:1:2000:2:24\n7100:1:1:2000:2:24\n").unwrap_err().contains("already"));
        assert!(Markets::load(None).unwrap().is_empty());
    }

    #[test]
    fn the_tax_is_a_percent_of_the_price_rounded_down() {
        let m = markets();
        assert_eq!(m.market(7100).unwrap().fee(1000), 10);
        assert_eq!(m.market(7100).unwrap().fee(99), 0);
        assert_eq!(m.market(7200).unwrap().fee(1000), 50);
    }

    #[test]
    fn lots_hold_one_ten_or_a_hundred_objects() {
        let mut m = markets();
        let a = m.put(7100, "ana", 10, 0, 1, 9101, "", 0);
        let b = m.put(7100, "ana", 90, 1, 2, 9101, "", 0);
        let c = m.put(7100, "ana", 800, 2, 3, 9101, "", 0);
        assert_eq!([a, b, c].map(|id| m.get(id).unwrap().quantity()), [1, 10, 100]);
    }

    #[test]
    fn a_line_groups_the_same_model_and_effects_and_shows_the_lowest_price_of_each_lot() {
        let mut m = markets();
        m.put(7100, "ana", 50, 0, 1, 9101, "7e#1", 0);
        m.put(7100, "bia", 40, 0, 2, 9101, "7e#1", 0);
        m.put(7100, "ana", 900, 2, 3, 9101, "7e#1", 0);
        m.put(7100, "ana", 60, 0, 4, 9101, "7e#2", 0);
        let lines = m.lines_of(7100, 9101);
        assert_eq!(lines.len(), 2, "two effect texts are two lines");
        assert_eq!(lines[0].prices, [40, 0, 900], "no lot of ten: no price");
        assert_eq!(lines[1].prices, [60, 0, 0]);
        assert_ne!(lines[0].line, lines[1].line);
        assert!(m.lines_of(7200, 9101).is_empty(), "another market");
    }

    #[test]
    fn the_cheapest_listing_of_a_lot_wins_and_the_oldest_wins_a_tie() {
        let mut m = markets();
        let first = m.put(7100, "ana", 40, 0, 1, 9101, "", 0);
        m.put(7100, "bia", 40, 0, 2, 9101, "", 0);
        m.put(7100, "bia", 30, 1, 3, 9101, "", 0);
        let line = m.lines_of(7100, 9101)[0].line;
        assert_eq!(m.cheapest(7100, line, 0).unwrap().id, first);
        assert_eq!(m.cheapest(7100, line, 1).unwrap().price, 30);
        assert!(m.cheapest(7100, line, 2).is_none());
        m.remove(first);
        assert_eq!(m.cheapest(7100, line, 0).unwrap().seller, "bia");
    }

    #[test]
    fn a_category_lists_the_models_with_a_listing_by_item_type() {
        let mut m = markets();
        m.put(7100, "ana", 1, 0, 1, 9102, "", 0);
        m.put(7100, "ana", 1, 0, 2, 9101, "", 0);
        m.put(7100, "ana", 1, 0, 3, 9101, "x", 0);
        m.put(7100, "ana", 1, 0, 4, 9103, "", 0);
        let kind = |model: u32| Some(if model == 9103 { 9 } else { 1 });
        assert_eq!(m.models_in(7100, 1, kind), vec![9101, 9102]);
        assert_eq!(m.models_in(7100, 9, kind), vec![9103]);
        assert!(m.models_in(7100, 5, kind).is_empty());
    }

    #[test]
    fn an_account_counts_its_own_listings_in_each_market() {
        let mut m = markets();
        m.put(7100, "ana", 1, 0, 1, 9101, "", 0);
        m.put(7100, "ana", 1, 0, 2, 9101, "", 0);
        m.put(7100, "bia", 1, 0, 3, 9101, "", 0);
        m.put(7200, "ana", 1, 0, 4, 9101, "", 0);
        assert_eq!(m.count_of(7100, "ana"), 2);
        assert_eq!(m.mine(7100, "bia").len(), 1);
        assert_eq!(m.count_of(7200, "ana"), 1);
        assert_eq!(m.count_of(7100, "cris"), 0);
    }

    #[test]
    fn the_average_price_is_the_price_of_one_unit_over_all_the_sales_of_the_model() {
        let mut m = markets();
        assert_eq!(m.average(9101), 0);
        m.record_sale(9101, 1, 50);
        m.record_sale(9101, 10, 250);
        assert_eq!(m.average(9101), 300 / 11);
        assert_eq!(m.average(9102), 0);
    }

    #[test]
    fn a_listing_expires_after_the_hours_of_its_market() {
        let mut m = markets();
        let id = m.put(7100, "ana", 1, 0, 1, 9101, "", 1000);
        assert!(m.expired(1000 + 24 * 3600 - 1).is_empty());
        let gone = m.expired(1000 + 24 * 3600);
        assert_eq!(gone.len(), 1);
        assert_eq!(gone[0].id, id);
        assert!(m.get(id).is_none());
    }

    #[test]
    fn the_rows_come_back_with_the_same_lines_and_the_next_number_goes_on() {
        let mut m = markets();
        m.put(7100, "ana", 50, 0, 1, 9101, "7e#1", 5);
        m.put(7100, "bia", 70, 1, 2, 9102, "", 6);
        let rows = m.rows();
        let mut back = markets().with_rows(&rows);
        assert_eq!(back.rows(), rows);
        assert_eq!(back.lines_of(7100, 9101), m.lines_of(7100, 9101));
        assert_eq!(back.put(7100, "ana", 1, 0, 3, 9101, "", 7), 3);
        let stray = store::markets::ListingRow { market: 1, ..rows[0].clone() };
        assert!(markets().with_rows(&[stray]).rows().is_empty(), "a market out of the table is left out");
    }

    #[test]
    fn the_objects_of_a_market_have_their_own_owner_name() {
        assert_eq!(owner(7100), "$market7100");
    }
}
