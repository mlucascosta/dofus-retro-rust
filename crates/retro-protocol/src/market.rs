//! The market packets (`EH*`, `EL`, `EmK`): the lines of one kind of object with the lowest price of each lot size, and
//! the objects of the character that are for sale. Written from `ESPECIFICACOES/41-servidor-jogo.md` §32.

/// The lot sizes of a market, as the client counts them: 1, 2 and 3 for one, ten and a hundred objects.
pub const LOT_SIZES: [u32; 3] = [1, 10, 100];

/// The exchange kind of the window that buys.
pub const EXCHANGE_MARKET_BUY: u8 = 11;
/// The exchange kind of the window that sells.
pub const EXCHANGE_MARKET_SELL: u8 = 10;

/// One line of the buying window: objects of one model with the same effects, with the lowest price of each lot size
/// (0 when there is no lot of that size).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketLine {
    pub line: u32,
    pub model: u32,
    pub effects: String,
    pub prices: [u64; 3],
}

fn price_text(p: u64) -> String {
    if p == 0 {
        String::new()
    } else {
        p.to_string()
    }
}

fn price_read(s: &str) -> Option<u64> {
    if s.is_empty() {
        Some(0)
    } else {
        s.parse().ok()
    }
}

impl MarketLine {
    /// `line;effects;price1;price10;price100;model`, one entry of `EHl`.
    pub fn read_entry(s: &str) -> Option<Self> {
        let mut c = s.split(';');
        let line = c.next()?.parse().ok()?;
        let effects = c.next()?.to_owned();
        let prices = [price_read(c.next()?)?, price_read(c.next()?)?, price_read(c.next()?)?];
        let model = c.next()?.parse().ok()?;
        if c.next().is_some() {
            return None;
        }
        Some(MarketLine { line, model, effects, prices })
    }

    pub fn write_entry(&self) -> String {
        let [a, b, c] = self.prices.map(price_text);
        format!("{};{};{a};{b};{c};{}", self.line, self.effects, self.model)
    }

    /// `line|model|effects|price1|price10|price100`, the body of `EHm+`.
    pub fn read_add(s: &str) -> Option<Self> {
        let mut c = s.split('|');
        let line = c.next()?.parse().ok()?;
        let model = c.next()?.parse().ok()?;
        let effects = c.next()?.to_owned();
        let prices = [price_read(c.next()?)?, price_read(c.next()?)?, price_read(c.next()?)?];
        if c.next().is_some() {
            return None;
        }
        Some(MarketLine { line, model, effects, prices })
    }

    pub fn write_add(&self) -> String {
        let [a, b, c] = self.prices.map(price_text);
        format!("{}|{}|{}|{a}|{b}|{c}", self.line, self.model, self.effects)
    }
}

/// An object of the character put up for sale: `listing;lot;model;effects;price;hours` in `EL`, and
/// `object|lot|model|effects|price|hours` in `EmK+` (`lot` is the number of objects, 1, 10 or 100).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketListingEntry {
    /// The number of the listing (what `EMO-` takes back); in `EmK+` the first field is the object number.
    pub id: u32,
    pub quantity: u32,
    pub model: u32,
    pub effects: String,
    pub price: u64,
    pub hours: u32,
}

impl MarketListingEntry {
    fn read_with(s: &str, sep: char) -> Option<Self> {
        let mut c = s.split(sep);
        let entry = MarketListingEntry {
            id: c.next()?.parse().ok()?,
            quantity: c.next()?.parse().ok()?,
            model: c.next()?.parse().ok()?,
            effects: c.next()?.to_owned(),
            price: c.next()?.parse().ok()?,
            hours: c.next()?.parse().ok()?,
        };
        if c.next().is_some() {
            return None;
        }
        Some(entry)
    }

    fn write_with(&self, sep: char) -> String {
        format!(
            "{}{sep}{}{sep}{}{sep}{}{sep}{}{sep}{}",
            self.id, self.quantity, self.model, self.effects, self.price, self.hours
        )
    }

    pub fn read_list(s: &str) -> Option<Self> {
        Self::read_with(s, ';')
    }

    pub fn write_list(&self) -> String {
        self.write_with(';')
    }

    pub fn read_move(s: &str) -> Option<Self> {
        Self::read_with(s, '|')
    }

    pub fn write_move(&self) -> String {
        self.write_with('|')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_listings_round_trip_and_an_empty_price_is_none() {
        let line = MarketLine { line: 4, model: 9101, effects: "7e#1#2#3".into(), prices: [50, 0, 900] };
        assert_eq!(line.write_entry(), "4;7e#1#2#3;50;;900;9101");
        assert_eq!(MarketLine::read_entry(&line.write_entry()), Some(line.clone()));
        assert_eq!(line.write_add(), "4|9101|7e#1#2#3|50||900");
        assert_eq!(MarketLine::read_add(&line.write_add()), Some(line));
        let entry =
            MarketListingEntry { id: 7, quantity: 10, model: 9101, effects: String::new(), price: 300, hours: 72 };
        assert_eq!(entry.write_list(), "7;10;9101;;300;72");
        assert_eq!(MarketListingEntry::read_list("7;10;9101;;300;72"), Some(entry.clone()));
        assert_eq!(MarketListingEntry::read_move(&entry.write_move()), Some(entry));
        assert_eq!(MarketListingEntry::read_list("7;10;9101;;300"), None);
    }
}
