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

/// One object of a merchant's shop (`EL`): `object;quantity;model;effects;price of one`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreLine {
    pub id: u32,
    pub quantity: u32,
    pub model: u32,
    pub effects: String,
    pub price: u64,
}

impl StoreLine {
    pub fn read(s: &str) -> Option<Self> {
        let c: Vec<&str> = s.split(';').collect();
        if c.len() != 5 {
            return None;
        }
        Some(StoreLine {
            id: c[0].parse().ok()?,
            quantity: c[1].parse().ok()?,
            model: c[2].parse().ok()?,
            effects: c[3].to_owned(),
            price: c[4].parse().ok()?,
        })
    }

    pub fn write(&self) -> String {
        format!("{};{};{};{};{}", self.id, self.quantity, self.model, self.effects, self.price)
    }
}

/// A member of the guild (`id;name;level;sprite;rank;experience given;share given;rights;connected;alignment;hours
/// since the last connection`), kept as it came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildMember {
    pub fields: Vec<String>,
}

impl GuildMember {
    pub fn read(s: &str) -> Option<Self> {
        let m = GuildMember { fields: s.split(';').map(str::to_owned).collect() };
        m.id().map(|_| m)
    }

    pub fn write(&self) -> String {
        self.fields.join(";")
    }

    fn number<T: std::str::FromStr>(&self, n: usize) -> Option<T> {
        self.fields.get(n)?.parse().ok()
    }

    pub fn id(&self) -> Option<i64> {
        self.number(0)
    }

    pub fn name(&self) -> &str {
        self.fields.get(1).map_or("", String::as_str)
    }

    pub fn level(&self) -> Option<u32> {
        self.number(2)
    }

    /// Rank in the guild (1 is the leader).
    pub fn rank(&self) -> Option<u32> {
        self.number(4)
    }

    pub fn connected(&self) -> bool {
        self.fields.get(8).is_some_and(|x| x == "1")
    }
}

/// A member of the group (`id;name;sprite;color;color;color;items;life,max;level;initiative;prospecting;side`), kept
/// as it came; the methods read what the panel shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyMember {
    pub fields: Vec<String>,
}

impl PartyMember {
    pub fn read(s: &str) -> Option<Self> {
        let m = PartyMember { fields: s.split(';').map(str::to_owned).collect() };
        m.id().map(|_| m)
    }

    pub fn write(&self) -> String {
        self.fields.join(";")
    }

    pub fn id(&self) -> Option<i64> {
        self.fields.first()?.parse().ok()
    }

    pub fn name(&self) -> &str {
        self.fields.get(1).map_or("", String::as_str)
    }

    /// Life now and at most.
    pub fn life(&self) -> Option<(i64, i64)> {
        let (now, max) = self.fields.get(7)?.split_once(',')?;
        Some((now.parse().ok()?, max.parse().ok()?))
    }

    pub fn level(&self) -> Option<u32> {
        self.fields.get(8)?.parse().ok()
    }
}

/// A friend or an enemy in a list: the nickname of the account and, when one of its characters is connected, what
/// is known about it (`;?;<name>;<level>;<alignment>;<breed>;<gender>;<sprite>`, kept as it came).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendEntry {
    pub nickname: String,
    /// Everything after the nickname (empty when nobody of the account is connected).
    pub details: String,
}

impl FriendEntry {
    pub fn read(s: &str) -> Self {
        let (nickname, details) = s.split_once(';').unwrap_or((s, ""));
        FriendEntry { nickname: nickname.to_owned(), details: details.to_owned() }
    }

    pub fn write(&self) -> String {
        if self.details.is_empty() {
            self.nickname.clone()
        } else {
            format!("{};{}", self.nickname, self.details)
        }
    }

    fn field(&self, n: usize) -> Option<&str> {
        self.details.split(';').nth(n).filter(|x| !x.is_empty())
    }

    pub fn connected(&self) -> bool {
        self.character().is_some()
    }

    /// Name of the connected character.
    pub fn character(&self) -> Option<&str> {
        self.field(1)
    }

    /// Its level (only friends on both sides see it; otherwise the server sends `?`).
    pub fn level(&self) -> Option<u32> {
        self.field(2)?.parse().ok()
    }
}

/// A skill of a job as the server lists it (`skill~a~b~c~d`). Gathering: `a` and `b` are the least and the most it
/// gives, `d` the time it takes in milliseconds. Crafting: `a` is how many ingredient slots it has, `b` is 0 and `d`
/// the chance of success in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobSkill {
    pub skill: u32,
    pub params: [i64; 4],
}

impl JobSkill {
    pub fn read(s: &str) -> Option<Self> {
        let mut c = s.split('~');
        let skill = c.next()?.parse().ok()?;
        let mut params = [0; 4];
        for p in &mut params {
            *p = c.next()?.parse().ok()?;
        }
        Some(JobSkill { skill, params })
    }

    pub fn write(&self) -> String {
        let [a, b, c, d] = self.params;
        format!("{}~{a}~{b}~{c}~{d}", self.skill)
    }

    /// A crafting skill has no "most it gives".
    pub fn crafts(&self) -> bool {
        self.params[1] == 0
    }
}

/// The skills of one job (`job;skill,skill,...`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobSkills {
    pub job: u32,
    pub skills: Vec<JobSkill>,
}

impl JobSkills {
    pub fn read(s: &str) -> Option<Self> {
        let (job, list) = s.split_once(';')?;
        let skills: Option<Vec<JobSkill>> = list.split(',').filter(|x| !x.is_empty()).map(JobSkill::read).collect();
        Some(JobSkills { job: job.parse().ok()?, skills: skills? })
    }

    pub fn write(&self) -> String {
        format!("{};{}", self.job, self.skills.iter().map(JobSkill::write).collect::<Vec<_>>().join(","))
    }
}

/// Level and experience of one job (`job;level;floor;experience;ceiling;`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobProgress {
    pub job: u32,
    pub level: u32,
    /// Experience where the level starts, now, and where the next level starts.
    pub experience: (i64, i64, i64),
}

impl JobProgress {
    pub fn read(s: &str) -> Option<Self> {
        let mut c = s.split(';');
        let (job, level) = (c.next()?.parse().ok()?, c.next()?.parse().ok()?);
        let experience = (c.next()?.parse().ok()?, c.next()?.parse().ok()?, c.next()?.parse().ok()?);
        Some(JobProgress { job, level, experience })
    }

    pub fn write(&self) -> String {
        let (a, b, c) = self.experience;
        format!("{};{};{a};{b};{c};", self.job, self.level)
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
/// Exchange kind of a workbench (crafting with a job skill).
pub const EXCHANGE_CRAFT: u8 = 3;

/// What came of a crafting attempt (`Ec`): the item model made (`K;<model>`), a failure that used the ingredients up
/// (`EF`), or ingredients nothing can be made of (`EI`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftResult {
    Made(u32),
    Failed,
    Impossible,
}

impl CraftResult {
    pub fn read(s: &str) -> Option<Self> {
        match s {
            "EF" => Some(CraftResult::Failed),
            "EI" => Some(CraftResult::Impossible),
            _ => Some(CraftResult::Made(s.strip_prefix("K;")?.parse().ok()?)),
        }
    }

    pub fn write(&self) -> String {
        match self {
            CraftResult::Made(m) => format!("K;{m}"),
            CraftResult::Failed => "EF".to_owned(),
            CraftResult::Impossible => "EI".to_owned(),
        }
    }
}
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
