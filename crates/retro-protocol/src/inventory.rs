//! Items the character carries (`17-personagem.md`): the item list of the selected character and the messages that
//! change it (`OAKO`, `OCO`, `OM`, `OQ`, `OR`).

/// Where a worn item sits (the position number of the protocol).
pub mod slot {
    pub const AMULET: u8 = 0;
    pub const WEAPON: u8 = 1;
    pub const RING_LEFT: u8 = 2;
    pub const BELT: u8 = 3;
    pub const RING_RIGHT: u8 = 4;
    pub const BOOTS: u8 = 5;
    pub const HAT: u8 = 6;
    pub const CAPE: u8 = 7;
    pub const PET: u8 = 8;
    /// First of the six trophy slots (9 to 14).
    pub const TROPHY_FIRST: u8 = 9;
    pub const TROPHY_LAST: u8 = 14;
    pub const SHIELD: u8 = 15;
    /// Last position that is a piece of equipment the player puts on (above it: states the server gives).
    pub const LAST_WORN: u8 = 15;
}

/// One item: `id~model~quantity~position~effects`, the numbers in hexadecimal, the position empty when the item is
/// in the bag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarriedItem {
    /// Number of this item (unique in the world).
    pub id: u32,
    /// Item model (the entry of the items lang).
    pub model: u32,
    pub quantity: u32,
    /// Position when worn; none in the bag.
    pub position: Option<u8>,
    /// Effects, as they came (`effect#value#value#value#text`, separated by `,`).
    pub effects: String,
}

impl CarriedItem {
    pub fn read(s: &str) -> Option<Self> {
        let mut c = s.splitn(5, '~');
        let hex = |x: Option<&str>| u32::from_str_radix(x?, 16).ok();
        let (id, model, quantity) = (hex(c.next())?, hex(c.next())?, hex(c.next())?);
        let position = match c.next()? {
            "" => None,
            p => Some(u8::from_str_radix(p, 16).ok()?),
        };
        Some(CarriedItem { id, model, quantity, position, effects: c.next().unwrap_or("").to_owned() })
    }

    pub fn write(&self) -> String {
        let position = self.position.map(|p| format!("{p:x}")).unwrap_or_default();
        format!("{:x}~{:x}~{:x}~{}~{}", self.id, self.model, self.quantity, position, self.effects)
    }

    /// A list of items separated by `;` (empty entries are skipped). None when an entry is malformed.
    pub fn read_list(s: &str) -> Option<Vec<Self>> {
        s.split(';').filter(|i| !i.is_empty()).map(CarriedItem::read).collect()
    }

    pub fn write_list(items: &[CarriedItem]) -> String {
        items.iter().map(|i| format!("{};", i.write())).collect()
    }

    pub fn worn(&self) -> bool {
        self.position.is_some_and(|p| p <= slot::LAST_WORN)
    }
}

/// One thing an NPC sells (`model;effects;currency;price;;`): the item model, the effects it comes with, the item
/// that pays for it when it is not kamas, and the price of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopOffer {
    pub model: u32,
    pub effects: String,
    /// Item model that is the currency; none = kamas.
    pub currency: Option<u32>,
    pub price: i64,
    /// Fields after the price, as they came.
    pub rest: String,
}

impl ShopOffer {
    pub fn read(s: &str) -> Option<Self> {
        let mut c = s.splitn(5, ';');
        let model = c.next()?.parse().ok()?;
        let effects = c.next()?.to_owned();
        let currency = match c.next()? {
            "" => None,
            n => Some(n.parse().ok()?),
        };
        let price = c.next()?.parse().ok()?;
        Some(ShopOffer { model, effects, currency, price, rest: c.next().unwrap_or("").to_owned() })
    }

    pub fn write(&self) -> String {
        let currency = self.currency.map(|c| c.to_string()).unwrap_or_default();
        format!("{};{};{};{};{}", self.model, self.effects, currency, self.price, self.rest)
    }
}

/// A quest of the character in the quest list (`id;finished;order;account;repeatable`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestEntry {
    pub id: u32,
    pub finished: bool,
    /// Fields after `finished`, as they came (sort order, bound to the account, repeatable).
    pub rest: String,
}

impl QuestEntry {
    pub fn read(s: &str) -> Option<Self> {
        let mut c = s.splitn(3, ';');
        let id = c.next()?.parse().ok()?;
        let finished = match c.next()? {
            "1" => true,
            "0" => false,
            _ => return None,
        };
        Some(QuestEntry { id, finished, rest: c.next().unwrap_or("").to_owned() })
    }

    pub fn write(&self) -> String {
        format!("{};{};{}", self.id, u8::from(self.finished), self.rest)
    }
}

/// Where the character is in a quest (`QS`): the step, its objectives and whether each one is done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestStatus {
    pub quest: u32,
    /// Fields after the quest number in the first group (bound to the account, repeatable), as they came.
    pub flags: String,
    pub step: u32,
    pub objectives: Vec<(u32, bool)>,
    /// Groups after the objectives (previous step, next step, dialog question), as they came.
    pub rest: Vec<String>,
}

impl QuestStatus {
    pub fn read(s: &str) -> Option<Self> {
        let mut g = s.split('|');
        let (quest, flags) = {
            let head = g.next()?;
            let (q, f) = head.split_once(';').unwrap_or((head, ""));
            (q.parse().ok()?, f.to_owned())
        };
        let step = g.next()?.parse().ok()?;
        let objectives: Option<Vec<(u32, bool)>> = g
            .next()?
            .split(';')
            .filter(|o| !o.is_empty())
            .map(|o| {
                let (id, done) = o.split_once(',')?;
                Some((id.parse().ok()?, done == "1"))
            })
            .collect();
        Some(QuestStatus { quest, flags, step, objectives: objectives?, rest: g.map(str::to_owned).collect() })
    }

    pub fn write(&self) -> String {
        let head =
            if self.flags.is_empty() { self.quest.to_string() } else { format!("{};{}", self.quest, self.flags) };
        let objectives: Vec<String> = self.objectives.iter().map(|(id, d)| format!("{id},{}", u8::from(*d))).collect();
        let mut groups = vec![head, self.step.to_string(), objectives.join(";")];
        groups.extend(self.rest.iter().cloned());
        groups.join("|")
    }
}

/// Kind of exchange of `ER`/`ECK`: 0 is the shop of an NPC (the other kinds come with their own parts of the port).
pub const EXCHANGE_NPC_SHOP: u8 = 0;
/// Kind 5: the bank of the account.
pub const EXCHANGE_BANK: u8 = 5;
/// Kind 1: a trade between two players.
pub const EXCHANGE_PLAYER: u8 = 1;

/// An item put in or taken out of a trade (`EMKO`/`EmKO`): `+<item>|<quantity>[|<model>|<effects>]` or `-<item>`.
/// The quantity is the total of that item now in the trade; the model and effects only come for the other side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeItem {
    pub add: bool,
    pub item: u32,
    pub quantity: u32,
    pub model: Option<u32>,
    pub effects: String,
}

impl TradeItem {
    pub fn read(s: &str) -> Option<Self> {
        let add = match s.chars().next()? {
            '+' => true,
            '-' => false,
            _ => return None,
        };
        let mut c = s[1..].splitn(4, '|');
        let item = c.next()?.parse().ok()?;
        let quantity = match c.next() {
            Some(q) => q.parse().ok()?,
            None => 0,
        };
        let model = match c.next() {
            Some(m) => Some(m.parse().ok()?),
            None => None,
        };
        Some(TradeItem { add, item, quantity, model, effects: c.next().unwrap_or("").to_owned() })
    }

    pub fn write(&self) -> String {
        let sign = if self.add { '+' } else { '-' };
        match (self.add, self.model) {
            (false, _) => format!("{sign}{}", self.item),
            (true, Some(m)) => format!("{sign}{}|{}|{m}|{}", self.item, self.quantity, self.effects),
            (true, None) => format!("{sign}{}|{}", self.item, self.quantity),
        }
    }
}

/// Base stats the player raises with capital points (the number of `AB`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BaseStat {
    Strength,
    Vitality,
    Wisdom,
    Chance,
    Agility,
    Intelligence,
}

impl BaseStat {
    pub const ALL: [BaseStat; 6] = [
        BaseStat::Vitality,
        BaseStat::Wisdom,
        BaseStat::Strength,
        BaseStat::Intelligence,
        BaseStat::Chance,
        BaseStat::Agility,
    ];

    pub fn number(self) -> u8 {
        match self {
            BaseStat::Strength => 10,
            BaseStat::Vitality => 11,
            BaseStat::Wisdom => 12,
            BaseStat::Chance => 13,
            BaseStat::Agility => 14,
            BaseStat::Intelligence => 15,
        }
    }

    pub fn from_number(n: u8) -> Option<Self> {
        BaseStat::ALL.into_iter().find(|s| s.number() == n)
    }
}
