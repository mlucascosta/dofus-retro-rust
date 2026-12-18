//! The market windows (`BigStore*` templates): what the server said while a market is open, and the packets the
//! controls send. A model built from the messages (no pixels): the window that buys lists the models of a category, the
//! lines of a model with the lowest price of each lot, and buys; the window that sells lists the objects of the account
//! for sale and puts one more up. Which control is which is to be confirmed by the author when the templates are drawn.

use retro_protocol::market::{MarketLine, MarketListingEntry, EXCHANGE_MARKET_SELL};
use retro_protocol::{ClientMessage as C, ServerMessage as S};

/// What the market says about itself when it opens (`1,10,100;<categories>;<tax>;<level>;<listings>;-1;<hours>`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MarketInfo {
    /// The item types the market lists.
    pub categories: Vec<u32>,
    /// The tax in percent of the price.
    pub tax: f32,
    pub level_max: u32,
    pub max_listings: u32,
    pub hours: u32,
}

impl MarketInfo {
    pub fn parse(text: &str) -> Option<Self> {
        let f: Vec<&str> = text.split(';').collect();
        if f.len() != 7 {
            return None;
        }
        let categories = f[1].split(',').filter(|c| !c.is_empty()).map(|c| c.parse().ok()).collect::<Option<_>>()?;
        Some(MarketInfo {
            categories,
            tax: f[2].parse().ok()?,
            level_max: f[3].parse().ok()?,
            max_listings: f[4].parse().ok()?,
            hours: f[6].parse().ok()?,
        })
    }

    /// The tax of a price, as the server counts it.
    pub fn fee(&self, price: u64) -> u64 {
        (price as f32 * (self.tax / 100.0)) as u64
    }
}

/// The market window open now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MarketState {
    /// The window that sells (otherwise the one that buys).
    pub selling: bool,
    pub info: MarketInfo,
    /// The last category listed and its models.
    pub category: Option<(u32, Vec<u32>)>,
    /// The last model shown and its lines.
    pub model: Option<u32>,
    pub lines: Vec<MarketLine>,
    /// The average price of the last model asked.
    pub average: Option<(u32, u64)>,
    /// What the last search found (None before any search).
    pub found: Option<bool>,
    /// The objects of the account for sale (the selling window).
    pub mine: Vec<MarketListingEntry>,
}

impl MarketState {
    /// The window the server opened (`ECK10` or `ECK11`).
    pub fn opened(kind: u8, info: &str) -> Self {
        MarketState {
            selling: kind == EXCHANGE_MARKET_SELL,
            info: MarketInfo::parse(info).unwrap_or_default(),
            ..Self::default()
        }
    }

    /// Takes in a message of the market. Anything else is ignored.
    pub fn apply(&mut self, m: &S) {
        match m {
            S::MarketCategory { category, models } => self.category = Some((*category, models.clone())),
            S::MarketLines { model, lines } => {
                self.model = Some(*model);
                self.lines = lines.clone();
            }
            S::MarketLineAdd(line) => match self.lines.iter_mut().find(|l| l.line == line.line) {
                Some(l) => *l = line.clone(),
                None => self.lines.push(line.clone()),
            },
            S::MarketLineDel(line) => self.lines.retain(|l| l.line != *line),
            S::MarketAverage { model, price } => self.average = Some((*model, *price)),
            S::MarketSearch(found) => self.found = Some(*found),
            S::MarketMine(list) => self.mine = list.clone(),
            S::MarketMoved { add: false, text } => {
                if let Ok(id) = text.parse::<u32>() {
                    self.mine.retain(|e| e.id != id);
                }
            }
            S::MarketMoved { add: true, text } => {
                if let Some(entry) = MarketListingEntry::read_move(text) {
                    self.mine.retain(|e| e.id != entry.id);
                    self.mine.push(entry);
                }
            }
            _ => {}
        }
    }

    /// The lowest price of a lot size (0, 1 or 2) in a line, if there is one.
    pub fn price(&self, line: u32, lot: usize) -> Option<u64> {
        self.lines.iter().find(|l| l.line == line).and_then(|l| l.prices.get(lot)).copied().filter(|p| *p > 0)
    }

    /// `ER11|` / `ER10|`: asks to open a window.
    pub fn ask_open(selling: bool) -> C {
        C::ExchangeRequest { kind: if selling { 10 } else { 11 }, target: 0 }
    }

    /// The click on a category.
    pub fn ask_category(category: u32) -> C {
        C::MarketCategory(category)
    }

    /// The click on a model: its lines and its average price.
    pub fn ask_model(model: u32) -> Vec<C> {
        vec![C::MarketLines(model), C::MarketAverage(model)]
    }

    /// The click on buy for the lot size (0, 1 or 2) of a line, at the price the window shows; None when the line has
    /// no lot of that size.
    pub fn ask_buy(&self, line: u32, lot: usize) -> Option<C> {
        let price = self.price(line, lot)?;
        Some(C::MarketBuy { line, lot: u8::try_from(lot).ok()? + 1, price })
    }

    /// The click on sell for an object of the bag: the lot size (0, 1 or 2) and the price typed.
    pub fn ask_put(item: u32, lot: u8, price: u64) -> C {
        C::MarketPut { item, lot: lot + 1, price }
    }

    /// The click on take back for a listing of the account.
    pub fn ask_take(listing: u32) -> C {
        C::TradeItem { add: false, item: listing, quantity: 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: &str = "1,10,100;1,9;1.0;2000;200;-1;1500";

    fn line(n: u32, prices: [u64; 3]) -> MarketLine {
        MarketLine { line: n, model: 9101, effects: String::new(), prices }
    }

    #[test]
    fn the_window_opens_with_what_the_market_says_about_itself() {
        let w = MarketState::opened(11, INFO);
        assert!(!w.selling);
        assert_eq!(
            w.info,
            MarketInfo { categories: vec![1, 9], tax: 1.0, level_max: 2000, max_listings: 200, hours: 1500 }
        );
        assert!(MarketState::opened(10, INFO).selling);
        assert_eq!(MarketInfo::parse("1,10,100;1;x;1;1;-1;1"), None);
        assert_eq!(w.info.fee(1000), 10);
    }

    #[test]
    fn the_lines_follow_the_server_and_a_line_that_is_gone_leaves_the_list() {
        let mut w = MarketState::opened(11, INFO);
        w.apply(&S::MarketLines { model: 9101, lines: vec![line(1, [50, 0, 0]), line(2, [70, 0, 900])] });
        w.apply(&S::MarketLineAdd(line(1, [40, 0, 0])));
        w.apply(&S::MarketLineAdd(line(3, [5, 0, 0])));
        w.apply(&S::MarketLineDel(2));
        assert_eq!(w.lines.iter().map(|l| l.line).collect::<Vec<_>>(), vec![1, 3]);
        assert_eq!(w.price(1, 0), Some(40));
        assert_eq!(w.price(1, 1), None, "no lot of ten");
        w.apply(&S::MarketCategory { category: 1, models: vec![9101] });
        w.apply(&S::MarketAverage { model: 9101, price: 45 });
        w.apply(&S::MarketSearch(true));
        assert_eq!((w.category.clone(), w.average, w.found), (Some((1, vec![9101])), Some((9101, 45)), Some(true)));
    }

    #[test]
    fn the_questions_carry_the_lot_the_client_counts_from_one() {
        let mut w = MarketState::opened(11, INFO);
        w.apply(&S::MarketLines { model: 9101, lines: vec![line(1, [50, 0, 900])] });
        assert_eq!(w.ask_buy(1, 2), Some(C::MarketBuy { line: 1, lot: 3, price: 900 }));
        assert_eq!(w.ask_buy(1, 1), None);
        assert_eq!(MarketState::ask_put(8, 1, 300), C::MarketPut { item: 8, lot: 2, price: 300 });
        assert_eq!(MarketState::ask_open(true), C::ExchangeRequest { kind: 10, target: 0 });
        assert_eq!(MarketState::ask_model(9101), vec![C::MarketLines(9101), C::MarketAverage(9101)]);
        assert_eq!(MarketState::ask_category(9), C::MarketCategory(9));
        assert_eq!(MarketState::ask_take(4), C::TradeItem { add: false, item: 4, quantity: 1 });
    }

    #[test]
    fn the_list_of_the_account_follows_what_is_put_up_and_taken_back() {
        let mut w = MarketState::opened(10, INFO);
        let a = MarketListingEntry { id: 1, quantity: 10, model: 9101, effects: String::new(), price: 300, hours: 24 };
        w.apply(&S::MarketMine(vec![a.clone()]));
        let b = MarketListingEntry { id: 2, quantity: 1, ..a.clone() };
        w.apply(&S::MarketMoved { add: true, text: b.write_move() });
        assert_eq!(w.mine, vec![a.clone(), b.clone()]);
        w.apply(&S::MarketMoved { add: false, text: "1".into() });
        assert_eq!(w.mine, vec![b]);
    }
}
