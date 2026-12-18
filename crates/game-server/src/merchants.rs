//! The stands of the characters and the merchants (spec 41 §33). A character puts objects of its bag on a stand with a
//! price for one; the objects leave the bag and stay in the inventory in the name of the stand. When it pays the tax and
//! leaves, it stays on the map as a merchant (a character that is not connected): the others open its stand and buy.
//! Nothing here touches a socket or a clock.

use crate::inventories::Inventories;
use retro_protocol::map::Actor;
use std::collections::{BTreeMap, BTreeSet};

/// The name the objects on the stand of a character are kept under in the inventory file.
pub fn owner(name: &str) -> String {
    format!("$stand{name}")
}

/// The tax is this part of the price of everything on the stand (1 in 1000).
pub const TAX_DIVISOR: u64 = 1000;

/// How many merchants a map takes, and how many the maps of the big markets take.
pub const MERCHANTS_PER_MAP: usize = 6;

pub const MERCHANTS_ON_BIG_MAP: usize = 25;

/// The maps that take 25 merchants.
pub const BIG_MAPS: [u32; 6] = [33, 38, 4601, 4259, 8036, 10301];

/// The most merchants `map` takes.
pub fn limit_of(map: u32) -> usize {
    if BIG_MAPS.contains(&map) {
        MERCHANTS_ON_BIG_MAP
    } else {
        MERCHANTS_PER_MAP
    }
}

/// Where a merchant stands: its map, cell and the way it looks (1 to 3, drawn when it is left).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub map: u32,
    pub cell: i32,
    pub direction: u8,
}

/// The stand of one character: the price of one unit of each object on it, and where it stands as a merchant.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stand {
    pub prices: Vec<(u32, u64)>,
    pub placed: Option<Placed>,
}

/// What `rows` gives and `with_rows` takes: the character, its prices and its place.
pub type Row = (i64, Vec<(u32, u64)>, Option<Placed>);

/// The stands of all the characters, and who has a public workshop open.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Merchants {
    stands: BTreeMap<i64, Stand>,
    /// The characters whose workshop shows in the book of artisans (not kept when the server stops).
    public: BTreeSet<i64>,
    /// The maps that take no merchant (spec 41 §33): the arenas and the ones the map scripts forbid.
    banned: BTreeSet<u32>,
}

/// The file of the maps that forbid merchants: one map number per line.
pub const BANNED_FILE: &str = "mapas-sem-comerciante.txt";

/// The maps of the arenas, where the game takes no merchant either.
pub const ARENA_MAPS: [u32; 8] = [10131, 10132, 10133, 10134, 10135, 10136, 10137, 10138];

impl Merchants {
    pub fn with_rows(mut self, rows: &[Row]) -> Self {
        for (character, prices, placed) in rows {
            self.stands.insert(*character, Stand { prices: prices.clone(), placed: *placed });
        }
        self
    }

    /// The stands that hold something or stand on a map, for the store.
    pub fn rows(&self) -> Vec<Row> {
        self.stands
            .iter()
            .filter(|(_, s)| !s.prices.is_empty() || s.placed.is_some())
            .map(|(c, s)| (*c, s.prices.clone(), s.placed))
            .collect()
    }

    pub fn stand(&self, character: i64) -> Option<&Stand> {
        self.stands.get(&character)
    }

    /// The price of one unit of the object on the stand.
    pub fn price(&self, character: i64, object: u32) -> Option<u64> {
        self.stands.get(&character)?.prices.iter().find(|(o, _)| *o == object).map(|(_, p)| *p)
    }

    /// Sets the price of an object of the stand (a new one goes to the end of the list).
    pub fn set_price(&mut self, character: i64, object: u32, price: u64) {
        let stand = self.stands.entry(character).or_default();
        match stand.prices.iter_mut().find(|(o, _)| *o == object) {
            Some(entry) => entry.1 = price,
            None => stand.prices.push((object, price)),
        }
    }

    /// The object is not on the stand any more.
    pub fn remove_object(&mut self, character: i64, object: u32) {
        if let Some(stand) = self.stands.get_mut(&character) {
            stand.prices.retain(|(o, _)| *o != object);
        }
    }

    /// The merchant stands on the map: the characters whose stand has a place there, in order.
    pub fn on_map(&self, map: u32) -> Vec<(i64, Placed)> {
        self.stands.iter().filter_map(|(c, s)| s.placed.filter(|p| p.map == map).map(|p| (*c, p))).collect()
    }

    pub fn placed(&self, character: i64) -> Option<Placed> {
        self.stands.get(&character)?.placed
    }

    pub fn place(&mut self, character: i64, at: Placed) {
        self.stands.entry(character).or_default().placed = Some(at);
    }

    /// The merchant goes back to being a character: returns where it stood.
    pub fn unplace(&mut self, character: i64) -> Option<Placed> {
        self.stands.get_mut(&character)?.placed.take()
    }

    /// The characters with a public workshop open, for the store.
    pub fn public_rows(&self) -> Vec<i64> {
        self.public.iter().copied().collect()
    }

    /// Opens again the public workshops the store kept.
    /// Takes the maps that forbid merchants from the text of [`BANNED_FILE`]; a line that is no number is refused.
    pub fn with_banned(mut self, text: &str) -> Result<Self, String> {
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let map = line.parse().map_err(|_| format!("{BANNED_FILE} line {}: not a map number", n + 1))?;
            self.banned.insert(map);
        }
        Ok(self)
    }

    /// Reads [`BANNED_FILE`] from the folder of the tables; without a folder or a file no map is banned.
    pub fn load_banned(self, dir: Option<&std::path::Path>) -> Result<Self, String> {
        let Some(path) = dir.map(|d| d.join(BANNED_FILE)).filter(|p| p.exists()) else {
            return Ok(self);
        };
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.with_banned(&text)
    }

    /// Whether `map` takes no merchant: an arena, or a map the scripts forbid.
    pub fn is_banned(&self, map: u32) -> bool {
        ARENA_MAPS.contains(&map) || self.banned.contains(&map)
    }

    pub fn with_public(mut self, characters: &[i64]) -> Self {
        self.public.extend(characters.iter().copied());
        self
    }

    pub fn set_public(&mut self, character: i64, on: bool) {
        if on {
            self.public.insert(character);
        } else {
            self.public.remove(&character);
        }
    }

    pub fn is_public(&self, character: i64) -> bool {
        self.public.contains(&character)
    }

    /// What leaving the character as a merchant costs: the price of everything on the stand, divided by 1000.
    pub fn tax(&self, character: i64, name: &str, inventories: &Inventories) -> u64 {
        let Some(stand) = self.stands.get(&character) else { return 0 };
        let held = inventories.of(&owner(name));
        let total: u64 = stand
            .prices
            .iter()
            .filter_map(|(o, price)| {
                held.iter().find(|i| i.id == *o).map(|i| price.saturating_mul(u64::from(i.quantity)))
            })
            .fold(0, u64::saturating_add);
        total / TAX_DIVISOR
    }
}

/// The merchant as the others on its map see it (`GM|+`): cell, direction, number, name, kind -5, its figure, the colors,
/// no accessories, no guild.
pub fn actor(id: i64, name: &str, figure: u32, colors: &[retro_protocol::ids::Color; 3], at: Placed) -> Actor {
    Actor {
        fields: vec![
            at.cell.to_string(),
            at.direction.to_string(),
            "0".into(),
            id.to_string(),
            name.into(),
            "-5".into(),
            format!("{figure}^100"),
            colors[0].hexadecimal(),
            colors[1].hexadecimal(),
            colors[2].hexadecimal(),
            String::new(),
            String::new(),
            String::new(),
            "0".into(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_protocol::map::ActorKind;

    #[test]
    fn the_big_maps_take_25_merchants_and_the_others_6() {
        assert_eq!(limit_of(33), 25);
        assert_eq!(limit_of(10301), 25);
        assert_eq!(limit_of(1001), 6);
    }

    #[test]
    fn the_arenas_and_the_listed_maps_take_no_merchant() {
        let m = Merchants::default().with_banned("# maps\n2000\n\n3000\n").unwrap();
        assert!(m.is_banned(2000) && m.is_banned(3000) && m.is_banned(10131));
        assert!(!m.is_banned(1001));
        assert!(Merchants::default().with_banned("x\n").is_err());
    }

    #[test]
    fn a_price_is_set_changed_and_removed_with_its_object() {
        let mut m = Merchants::default();
        m.set_price(1, 10, 500);
        m.set_price(1, 11, 70);
        m.set_price(1, 10, 450);
        assert_eq!(m.price(1, 10), Some(450));
        assert_eq!(m.stand(1).unwrap().prices, vec![(10, 450), (11, 70)], "the order of the first time");
        m.remove_object(1, 10);
        assert_eq!(m.price(1, 10), None);
        assert_eq!(m.price(2, 11), None, "another character has no such price");
    }

    #[test]
    fn the_tax_is_a_thousandth_of_everything_on_the_stand_rounded_down() {
        let mut inventories = Inventories::default();
        let a = inventories.give(&owner("Bow"), 9101, 3, "");
        let b = inventories.give(&owner("Bow"), 9102, 1, "");
        let mut m = Merchants::default();
        m.set_price(1, a, 700);
        m.set_price(1, b, 1999);
        assert_eq!(m.tax(1, "Bow", &inventories), (2100 + 1999) / 1000);
        assert_eq!(Merchants::default().tax(1, "Bow", &inventories), 0, "no stand, no tax");
    }

    #[test]
    fn a_merchant_stands_on_its_map_until_it_is_taken_off_and_the_rows_keep_the_stand() {
        let mut m = Merchants::default();
        m.set_price(7, 10, 5);
        let at = Placed { map: 1001, cell: 210, direction: 2 };
        m.place(7, at);
        assert_eq!(m.on_map(1001), vec![(7, at)]);
        assert!(m.on_map(1002).is_empty());
        let back = Merchants::default().with_rows(&m.rows());
        assert_eq!(back.stand(7), m.stand(7));
        assert_eq!(m.unplace(7), Some(at));
        assert_eq!(m.unplace(7), None);
        assert_eq!(m.rows().len(), 1, "the prices are still a stand");
        m.remove_object(7, 10);
        assert!(m.rows().is_empty(), "an empty stand off the map is not kept");
    }

    #[test]
    fn the_merchant_actor_has_kind_minus_five_and_its_cell_and_figure() {
        let colors =
            [retro_protocol::ids::Color(Some(255)), retro_protocol::ids::Color::NONE, retro_protocol::ids::Color::NONE];
        let a = actor(3, "Bow", 21, &colors, Placed { map: 1001, cell: 210, direction: 3 });
        assert_eq!(a.kind(), Some(ActorKind::Merchant));
        assert_eq!((a.id(), a.name()), (Some(3), "Bow"));
        assert_eq!(a.fields[0], "210");
        assert_eq!(a.fields[6], "21^100");
        assert_eq!(a.fields[7], "ff");
    }

    #[test]
    fn the_public_workshop_flag_is_kept_per_character() {
        let mut m = Merchants::default();
        m.set_public(4, true);
        assert!(m.is_public(4) && !m.is_public(5));
        m.set_public(4, false);
        assert!(!m.is_public(4));
    }
}
