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
