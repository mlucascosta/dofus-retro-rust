//! Breeding in the paddocks (spec 52 §7): what the players changed in a paddock (owner, price, guild, breeding objects),
//! what each kind of object does to a mount that passes over it, the pairing of two mounts, the gestation and the foals,
//! the colour of a foal, and the hour of rest. Pure: the caller gives the clock and the dice (`roll(low, high)` gives a
//! number from `low` to `high`, both included).

use crate::mounts::{generation, Mount, Mounts, MAX_FATIGUE};
use retro_protocol::ids::CharacterId;
use std::collections::BTreeMap;

/// One hour in milliseconds.
pub const HOUR_MS: i64 = 3_600_000;
/// The tiredness an hour of rest takes off every mount.
const REST_PER_HOUR: i32 = 10;
/// The love and the endurance a pairing takes off both mounts (before the tiredness factor).
const PAIRING_COST: i32 = 7500;
/// The most times a mount reproduces.
const MOST_REPRODUCTIONS: i32 = 20;
/// How many hours after the term a mother that did not give birth is still waited for (a week).
const LATE_HOURS: i64 = 24 * 7;

/// What a breeding object does to the mount that passes over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Raises the maturity (only while the serenity is near zero, and a young one grows).
    Maturity,
    /// Raises the endurance (only while the serenity is below zero).
    Endurance,
    /// Takes tiredness off and raises the energy.
    Energy,
    /// Raises the love (only while the serenity is above zero).
    Love,
    /// Raises the serenity.
    Serenity,
    /// Lowers the serenity.
    Calm,
}

/// The kind of breeding object of an item model, None for a model that is no breeding object.
/// The item the teleport to a paddock of the guild spends (`gf`, spec 53 §5.6).
pub const GUILD_PADDOCK_ITEM: u32 = 9035;

/// The check of the teleport to a paddock of the guild (`gf<map>`, spec 53 §5.6): the code of the notice that refuses it, or
/// Ok. A character with no guild, or a paddock of another guild (or of none), gets `1135`; one without the item `1159`.
pub fn guild_paddock_check(
    my_guild: Option<u32>,
    paddock_guild: Option<u32>,
    has_item: bool,
) -> Result<(), &'static str> {
    match (my_guild, paddock_guild) {
        (Some(mine), Some(theirs)) if mine == theirs => {}
        _ => return Err("1135"),
    }
    if has_item {
        Ok(())
    } else {
        Err("1159")
    }
}

pub fn kind_of(model: u32) -> Option<Kind> {
    match model {
        7590..=7605 | 7673..=7679 | 7682 => Some(Kind::Maturity),
        7775..=7798 => Some(Kind::Endurance),
        7606..=7621 | 7683..=7690 => Some(Kind::Energy),
        7634..=7637 | 7691..=7700 => Some(Kind::Love),
        7628 | 7622..=7624 | 7733..=7746 => Some(Kind::Serenity),
        7755..=7774 | 7625..=7627 | 7629 => Some(Kind::Calm),
        _ => None,
    }
}

/// The models whose durability does not wear when a mount uses them.
const NO_WEAR: [u32; 6] = [7798, 7605, 7606, 7625, 7628, 7634];

/// A breeding object placed on a cell of a paddock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParkObject {
    pub model: u32,
    /// The character that placed it.
    pub owner: CharacterId,
    pub durability: i32,
    pub max: i32,
}

impl ParkObject {
    /// One use: the durability goes down by one (not for the models that do not wear). Returns the potency of the use, the
    /// maximum durability, or 0 when the object is worn out.
    pub fn wear(&mut self) -> i32 {
        if !NO_WEAR.contains(&self.model) {
            self.durability -= 1;
        }
        if self.durability <= 0 {
            self.durability = 0;
            return 0;
        }
        self.max
    }
}

/// Why an object is not placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceRefusal {
    /// The character has no guild (`BN`).
    NoGuild,
    /// The guild rank may not arrange the paddock (`Im193`).
    NoRight,
    /// The cell takes no object, or has one already (`BN`).
    BadCell,
    /// The paddock has all the objects it takes (`Im1107`).
    Full,
}

/// What the players changed in one paddock; the table of `cercados.txt` has the rest.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParkState {
    /// The character that owns the paddock; None while nobody does (the price is then the base price).
    pub owner: Option<CharacterId>,
    /// The guild the paddock belongs to.
    pub guild: Option<u32>,
    /// The asking price; None before the first purchase, 0 for not for sale.
    pub price: Option<u32>,
    /// The breeding objects, by cell.
    pub objects: BTreeMap<i32, ParkObject>,
}

impl ParkState {
    /// The price asked: the base price until somebody owns the paddock.
    pub fn price_or(&self, base: u32) -> u32 {
        self.price.unwrap_or(base)
    }

    /// Places a breeding object. `cells` are the cells of the paddock that take one and `most` how many it takes.
    #[allow(clippy::too_many_arguments)]
    pub fn place(
        &mut self,
        cell: i32,
        object: ParkObject,
        cells: &[i32],
        most: u32,
        has_guild: bool,
        may_arrange: bool,
    ) -> Result<(), PlaceRefusal> {
        if !has_guild {
            return Err(PlaceRefusal::NoGuild);
        }
        if !may_arrange {
            return Err(PlaceRefusal::NoRight);
        }
        if !cells.contains(&cell) || self.objects.contains_key(&cell) {
            return Err(PlaceRefusal::BadCell);
        }
        if self.objects.len() >= most as usize {
            return Err(PlaceRefusal::Full);
        }
        self.objects.insert(cell, object);
        Ok(())
    }
}

/// The factor the tiredness puts on what a mount gains and loses (0 when it is at the limit).
pub fn fatigue_factor(fatigue: i32) -> f64 {
    match fatigue {
        161..=170 => 1.15,
        171..=180 => 1.30,
        181..=200 => 1.50,
        201..=210 => 1.80,
        211..=220 => 2.10,
        221..=230 => 2.50,
        231..=239 => 3.00,
        MAX_FATIGUE => 0.0,
        _ => 1.0,
    }
}

/// How the mount moved by an object that was used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Used {
    /// The mount is too tired, or ready to mate: nothing happens.
    Refused,
    /// The object had its effect (a zero potency leaves the mount as it was but for the drift of the serenity); `grew` is
    /// true when the size of a young mount changed.
    Done { potency: i32, grew: bool },
}

fn add(value: i32, delta: f64) -> i32 {
    (f64::from(value) + delta) as i32
}

impl Mount {
    fn factor(&self) -> f64 {
        fatigue_factor(self.fatigue)
    }

    /// Serenity drifts by 2 on every use of an object: down for a male, up for a female.
    fn drift(&mut self) {
        self.state = if self.sex == 0 { (self.state - 2).max(-10_000) } else { (self.state + 2).min(10_000) };
    }

    fn tire(&mut self) {
        self.fatigue = (self.fatigue + 1).min(MAX_FATIGUE);
    }

    fn has(&self, capacity: u32) -> bool {
        self.capacities.contains(&capacity)
    }

    /// The mount uses a breeding object it passes over (spec 52 §7.2).
    pub fn use_object(&mut self, object: &mut ParkObject) -> Used {
        let Some(kind) = kind_of(object.model) else { return Used::Refused };
        if self.fatigue >= MAX_FATIGUE || self.fecund() == 10 {
            return Used::Refused;
        }
        let potency = object.wear();
        let factor = self.factor();
        let mut grew = false;
        match kind {
            Kind::Calm => {
                self.state = add(self.state, -f64::from(potency / 100) * factor).max(-10_000);
                self.drift();
                self.tire();
            }
            Kind::Endurance => {
                if self.state < 0 {
                    self.endurance = add(self.endurance, f64::from(potency / 100) * factor);
                    if self.has(5) {
                        self.endurance += 1;
                    }
                    self.endurance = self.endurance.min(10_000);
                }
                self.drift();
                self.tire();
            }
            Kind::Energy => {
                self.fatigue = (self.fatigue - 20).max(0);
                self.energy = add(self.energy, f64::from(potency / 500) * factor);
                if self.has(1) {
                    self.energy += potency / 500;
                }
                self.energy = self.energy.min(self.max_energy());
                self.drift();
            }
            Kind::Love => {
                if self.state > 0 {
                    self.love = add(self.love, f64::from(potency / 100) * factor);
                    if self.has(6) {
                        self.love += potency / 500;
                    }
                    self.love = self.love.min(10_000);
                }
                self.drift();
                self.tire();
            }
            Kind::Serenity => {
                self.state = add(self.state, f64::from(potency / 100) * factor).min(10_000);
                self.drift();
                self.tire();
            }
            Kind::Maturity => {
                if (-2000..=2000).contains(&self.state) {
                    grew = self.mature(potency);
                }
                self.drift();
                self.tire();
            }
        }
        Used::Done { potency, grew }
    }

    /// Raises the maturity; a young mount grows to three quarters, then to its full size, as the maturity comes near its
    /// maximum. Returns true when the size changed.
    fn mature(&mut self, potency: i32) -> bool {
        let most = self.max_maturity();
        let mut grew = false;
        if self.maturity < most {
            self.maturity = add(self.maturity, f64::from(potency / 100) * self.factor());
            if self.has(7) {
                self.maturity += potency / 100;
            }
            if self.size < 100 && self.maturity > 0 {
                let parts = most / self.maturity;
                if parts <= 1 {
                    self.size = 100;
                    grew = true;
                } else if self.size < 75 && parts == 2 {
                    self.size = 75;
                    grew = true;
                }
            }
        }
        self.maturity = self.maturity.min(most);
        grew
    }

    /// The hour of rest: 10 points of tiredness come off.
    pub fn rest_hour(&mut self) {
        if self.fatigue > 0 {
            self.fatigue = (self.fatigue - REST_PER_HOUR).max(0);
        }
    }

    /// Whether the mount waits for its young.
    pub fn is_pregnant(&self) -> bool {
        self.fecundated.is_some()
    }

    fn pay_pairing(&mut self) {
        let cost = (f64::from(PAIRING_COST) * self.factor()) as i32;
        self.love = (self.love - cost).max(0);
        self.endurance = (self.endurance - cost).max(0);
    }

    fn reproduced(&mut self) {
        if self.reproduction != -1 {
            self.reproduction += 1;
        }
    }

    /// The hours of gestation of the mount: (36 + 12 · generation) / 2.
    pub fn gestation_hours(&self) -> i64 {
        i64::from((36 + 12 * generation(self.color)) / 2)
    }
}

/// Two mounts meet: a female and a male, both fecund and still under the most reproductions, mate. The female then
/// waits for its young, the male counts one more reproduction, and both pay love and endurance. Returns the numbers of
/// the female and of the male, or None when they do not mate.
pub fn pair(a: &mut Mount, b: &mut Mount, now_ms: i64) -> Option<(u32, u32)> {
    if a.sex == b.sex || a.fecund() == 0 || b.fecund() == 0 {
        return None;
    }
    if a.reproduction >= MOST_REPRODUCTIONS || b.reproduction >= MOST_REPRODUCTIONS {
        return None;
    }
    let (female, male) = if a.sex == 1 { (a, b) } else { (b, a) };
    female.fecundated = Some(now_ms);
    female.couple = Some(male.id);
    female.pay_pairing();
    male.pay_pairing();
    male.reproduced();
    Some((female.id, male.id))
}

/// What came of the wait of a pregnant mount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gestation {
    /// Not yet, or not pregnant.
    Waiting,
    /// The young are born: how many.
    Born(u32),
    /// A week past the term and nothing was born: the mother lost them.
    Lost,
}

/// How many young a litter has: one, two on a roll of 5 to 10 of 0 to 16, three on a 0 and three more than usual with a
/// reproductive parent (capacity 3); both parents reproductive double it.
pub fn litter(mother: &Mount, father: Option<&Mount>, roll: &mut dyn FnMut(i64, i64) -> i64) -> u32 {
    let father_has = father.is_some_and(|f| f.capacities.contains(&3));
    let mother_has = mother.capacities.contains(&3);
    let reproductive = mother_has || father_has;
    let extra = u32::from(reproductive);
    let mut young = 1 + extra;
    let value = roll(0, 16);
    let most = 3 + extra;
    if (5..=10).contains(&value) {
        young = if reproductive { 3 } else { 2 };
    } else if value < 1 {
        young = most;
    }
    if mother_has && father_has {
        young *= 2;
    }
    young
}

/// Looks at the gestation of `mother` at `now_ms`; on the birth and on the loss the gestation ends and the mother counts a
/// reproduction (a loss also costs love and endurance).
pub fn gestate(
    mother: &mut Mount,
    father: Option<&Mount>,
    now_ms: i64,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> Gestation {
    let Some(date) = mother.fecundated else { return Gestation::Waiting };
    let term = mother.gestation_hours();
    let hours = (now_ms - date) / HOUR_MS + 1;
    if term < hours && hours < term + LATE_HOURS {
        let young = litter(mother, father, roll);
        mother.reproduced();
        mother.fecundated = None;
        Gestation::Born(young)
    } else if hours >= term + LATE_HOURS {
        mother.reproduced();
        mother.pay_pairing();
        mother.fecundated = None;
        Gestation::Lost
    } else {
        Gestation::Waiting
    }
}

/// The colours that come from two colours (the smaller first), by the crossing table.
const CROSSINGS: &[(u32, u32, u32)] = &[
    (10, 18, 46),
    (10, 20, 38),
    (18, 20, 33),
    (33, 38, 17),
    (33, 46, 3),
    (10, 17, 62),
    (3, 10, 12),
    (17, 20, 36),
    (3, 20, 34),
    (17, 18, 44),
    (3, 18, 42),
    (3, 17, 51),
    (38, 51, 19),
    (46, 51, 22),
    (10, 19, 71),
    (10, 22, 70),
    (19, 20, 41),
    (20, 22, 40),
    (18, 19, 49),
    (18, 22, 48),
    (17, 19, 65),
    (17, 22, 64),
    (3, 19, 54),
    (3, 22, 53),
    (19, 22, 76),
    (53, 76, 15),
    (65, 76, 16),
    (10, 16, 11),
    (10, 15, 69),
    (16, 20, 37),
    (15, 20, 39),
    (16, 18, 45),
    (15, 18, 47),
    (16, 17, 61),
    (15, 17, 63),
    (3, 16, 9),
    (3, 15, 52),
    (16, 19, 68),
    (15, 19, 73),
    (16, 22, 67),
    (15, 22, 72),
    (15, 16, 66),
    (66, 68, 21),
    (66, 72, 23),
    (10, 21, 57),
    (20, 21, 35),
    (18, 21, 43),
    (3, 21, 50),
    (17, 21, 55),
    (16, 21, 56),
    (15, 21, 58),
    (21, 22, 59),
    (19, 21, 60),
    (20, 23, 77),
    (18, 23, 78),
    (3, 23, 79),
    (21, 23, 80),
    (17, 23, 82),
    (16, 23, 83),
    (10, 23, 84),
    (15, 23, 85),
    (22, 23, 86),
    (19, 23, 87),
];

/// The colours a mount can pass on, each as many times as its weight: its ancestors (25 for the parents, 10 for the
/// grandparents, 1 for the rest), and its own colour (33, or 100 when it has no known ancestor).
fn pool(m: &Mount, with_own: bool) -> Vec<u32> {
    let mut out = Vec::new();
    for (i, ancestor) in m.ancestors.split(',').enumerate() {
        let Ok(color) = ancestor.parse::<u32>() else { continue };
        let weight = match i + 1 {
            1 | 2 => 25,
            3..=6 => 10,
            _ => 1,
        };
        out.extend(std::iter::repeat_n(color, weight));
    }
    if with_own {
        let weight = if out.is_empty() { 100 } else { 33 };
        out.extend(std::iter::repeat_n(m.color, weight));
    }
    out
}

fn pick(pool: &[u32], roll: &mut dyn FnMut(i64, i64) -> i64) -> Option<u32> {
    if pool.is_empty() {
        return None;
    }
    pool.get(usize::try_from(roll(0, pool.len() as i64 - 1)).ok()?).copied()
}

/// The colour of a foal: each parent passes one colour (75 counts as 10); the pair of colours has a crossing colour in the
/// table, and the foal is one of the two colours or the crossing, with the same chance each. A pair without a crossing
/// gives the colour of a random ancestor of the two parents.
pub fn foal_color(mother: &Mount, father: &Mount, roll: &mut dyn FnMut(i64, i64) -> i64) -> u32 {
    let mut first = pick(&pool(mother, true), roll).unwrap_or(mother.color);
    let mut second = pick(&pool(father, true), roll).unwrap_or(father.color);
    for c in [&mut first, &mut second] {
        if *c == 75 {
            *c = 10;
        }
    }
    let (low, high) = (first.min(second), first.max(second));
    let crossing = if low == high {
        low
    } else {
        CROSSINGS.iter().find(|(a, b, _)| (*a, *b) == (low, high)).map_or(0, |(_, _, c)| *c)
    };
    if crossing == 0 {
        let mut all = pool(father, false);
        all.extend(pool(mother, false));
        return pick(&all, roll).unwrap_or(mother.color);
    }
    match roll(0, 2) {
        0 => low,
        1 => high,
        _ => crossing,
    }
}

/// A foal of `mother` and `father`: young (size 50), of the colour of `foal_color`, with a random sex and serenity, the
/// ancestors of both parents, and perhaps a capacity (1 in 21 a random one; with a parent that has some, 1 in 11 a
/// capacity of the father, or of the mother when the father has none, half of the time).
pub fn foal(id: u32, mother: &Mount, father: &Mount, roll: &mut dyn FnMut(i64, i64) -> i64) -> Mount {
    let color = foal_color(mother, father, roll);
    let sex = roll(0, 1) as u8;
    let mut baby = Mount::new(id, &mother.owner, color, sex, false);
    baby.state = roll(0, 20_000) as i32 - 10_000;
    let part = |m: &Mount, from: usize, to: usize| {
        m.ancestors.split(',').skip(from).take(to - from).collect::<Vec<_>>().join(",")
    };
    baby.ancestors = [
        father.color.to_string(),
        mother.color.to_string(),
        part(father, 0, 2),
        part(mother, 0, 2),
        part(father, 2, 6),
        part(mother, 2, 6),
    ]
    .join(",");
    if roll(0, 20) == 0 {
        baby.capacities.push(roll(1, 8) as u32);
    }
    if (!father.capacities.is_empty() || !mother.capacities.is_empty()) && roll(0, 10) == 0 && roll(0, 1) == 0 {
        let from = if father.capacities.is_empty() { &mother.capacities } else { &father.capacities };
        if let Some(c) = from.get(usize::try_from(roll(0, from.len() as i64 - 1)).unwrap_or(0)) {
            baby.capacities.push(*c);
        }
    }
    baby.size = 50;
    baby.reproduction = 0;
    baby.stable = mother.stable;
    baby
}

/// Every mount rests an hour (the server calls it once an hour).
pub fn rest_all(mounts: &mut Mounts) {
    for m in mounts.all_mut() {
        m.rest_hour();
    }
}

/// A mount out in a pen passes over one object of the paddock: the object the roll chooses among those placed. Returns the
/// cell, the object as it is now and whether the mount grew, or None when nothing was used.
pub fn graze(
    mounts: &mut Mounts,
    map: u32,
    mount: u32,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> Option<(i32, ParkObject, bool)> {
    let cells: Vec<i32> = mounts.park(map)?.objects.keys().copied().collect();
    let cell = *cells.get(usize::try_from(roll(0, cells.len() as i64 - 1)).ok()?)?;
    let mut object = mounts.park(map)?.objects.get(&cell)?.clone();
    let used = mounts.get_mut(mount).filter(|m| m.raising && m.stable == Some(map))?.use_object(&mut object);
    let Used::Done { grew, .. } = used else { return None };
    mounts.park_mut(map).objects.insert(cell, object.clone());
    Some((cell, object, grew))
}

/// Couples the mounts out in the pen of the paddock of `map` that can mate (each mount once). A wild male leaves the pen at
/// once and has no owner any more; he is deleted when the young are born. Returns the pairs (female, male).
pub fn pair_up(mounts: &mut Mounts, map: u32, now_ms: i64) -> Vec<(u32, u32)> {
    let ids = mounts.raising_ids(map);
    let mut out = Vec::new();
    let mut taken: Vec<u32> = Vec::new();
    for (i, a) in ids.iter().enumerate() {
        for b in &ids[i + 1..] {
            if taken.contains(a) || taken.contains(b) {
                continue;
            }
            let Some([x, y]) = mounts.get_two_mut(*a, *b) else { continue };
            if x.is_pregnant() || y.is_pregnant() {
                continue;
            }
            if let Some(mated) = pair(x, y, now_ms) {
                taken.extend([*a, *b]);
                out.push(mated);
            }
        }
    }
    for (_, male) in &out {
        if let Some(m) = mounts.get_mut(*male).filter(|m| m.savage) {
            m.raising = false;
            m.stable = None;
            m.owner = String::new();
        }
    }
    out
}

/// What the wait of the pregnant mounts of a paddock gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivery {
    /// The mother gave birth: her number and the numbers of the young, in the stable of the paddock.
    Born { mother: u32, owner: String, young: Vec<u32> },
    /// The mother lost the young.
    Lost { mother: u32, owner: String },
}

/// Looks at every pregnant mount of the paddock of `map` (in its stable or its pen) and delivers the young that are due:
/// the foals enter the stable of the paddock. A wild father is gone after the birth, and so is a wild mother.
pub fn deliver(mounts: &mut Mounts, map: u32, now_ms: i64, roll: &mut dyn FnMut(i64, i64) -> i64) -> Vec<Delivery> {
    let mothers: Vec<u32> =
        mounts.in_park_ids(map).into_iter().filter(|id| mounts.get(*id).is_some_and(Mount::is_pregnant)).collect();
    let mut out = Vec::new();
    for id in mothers {
        let father_id = mounts.get(id).and_then(|m| m.couple);
        let father = father_id.and_then(|f| mounts.get(f)).cloned();
        let Some(mother) = mounts.get_mut(id) else { continue };
        let owner = mother.owner.clone();
        match gestate(mother, father.as_ref(), now_ms, roll) {
            Gestation::Waiting => {}
            Gestation::Lost => {
                mother.couple = None;
                out.push(Delivery::Lost { mother: id, owner });
            }
            Gestation::Born(count) => {
                let snapshot = mother.clone();
                mother.couple = None;
                let wild_mother = mother.savage;
                let mate = father.clone().unwrap_or_else(|| snapshot.clone());
                let mut young = Vec::new();
                for _ in 0..count {
                    let number = mounts.next_id();
                    let baby = foal(number, &snapshot, &mate, roll);
                    mounts.insert(baby);
                    young.push(number);
                }
                if let Some(f) = father_id.filter(|_| father.as_ref().is_some_and(|f| f.savage)) {
                    mounts.remove(f);
                }
                if wild_mother {
                    mounts.remove(id);
                }
                out.push(Delivery::Born { mother: id, owner, young });
            }
        }
    }
    out
}

/// How often the mounts out in the pens use an object and look for a mate (milliseconds).
pub const GRAZE_EVERY_MS: i64 = 30_000;

/// The directions a mount walks in the pen (the four diagonals of the screen), and how many cells it goes at most.
pub const WALK_DIRECTIONS: [u8; 4] = [1, 3, 5, 7];
pub const WALK_CELLS: usize = 3;

/// Where one walk ends and whether an object blocks the next cell: the cell it ends on, the cell of the object just ahead
/// (None when the walk stops for another reason) and the path of steps taken.
fn walk_target(
    grid: &retro_game::grid::Grid,
    from: i32,
    direction: u8,
    door: i32,
    objects: &BTreeMap<i32, ParkObject>,
) -> (i32, Option<i32>, String) {
    use retro_protocol::path::encode_cell;
    let mut cell = from;
    let mut object_ahead = None;
    let mut path = String::new();
    for _ in 0..WALK_CELLS {
        let next = grid.neighbor(cell, direction, false);
        if next < 0 {
            break;
        }
        if objects.contains_key(&next) {
            object_ahead = Some(next);
            break;
        }
        if next == door || !grid.walkable(next, false) {
            break;
        }
        cell = next;
        path.push(char::from(b'a' + direction));
        path.push_str(&encode_cell(retro_protocol::ids::CellId(cell as u16)));
    }
    (cell, object_ahead, path)
}

/// One walk of a mount in the pen: from `from` toward `direction`, up to [`WALK_CELLS`] cells. It stops before a cell that
/// is off the map or not walkable, before the door of the paddock, and before a cell that holds a breeding object. The
/// cell it ends on and the movement notice (the path starts on the cell it leaves), or None when it cannot take one step.
pub fn walk_step(
    grid: &retro_game::grid::Grid,
    from: i32,
    direction: u8,
    door: i32,
    objects: &BTreeMap<i32, ParkObject>,
    action: u32,
    actor: i64,
) -> Option<(i32, retro_protocol::ServerMessage)> {
    use retro_protocol::path::{encode_cell, MovePath};
    let (cell, _, path) = walk_target(grid, from, direction, door, objects);
    if cell == from {
        return None;
    }
    let notice = MovePath::read(&format!("a{}{path}", encode_cell(retro_protocol::ids::CellId(from as u16)))).ok()?;
    Some((cell, retro_protocol::ServerMessage::Movement { action, actor, path: notice }))
}

/// When the server last gave the hour of rest and let the pens work.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Schedule {
    rested_hour: i64,
    grazed_at: i64,
    walked_at: i64,
    /// The wild mounts that mated and left their pen, not yet told to the map and the owner (the server drains it).
    pub left: Vec<Departure>,
}

/// A wild mount that mated in the pen of a paddock and left it (it has no owner any more).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    pub map: u32,
    pub mount: u32,
    /// The character that had raised it.
    pub owner: String,
}

/// An object of a paddock that changed: the map and the cell, and the object as it is now.
pub type Changed = (u32, i32, ParkObject);

/// A mount out in the pen of a paddock as the map shows it (`GM|+`, kind -9): the cell, the sprite of its color, its size, the
/// name of its owner and its level and color.
pub fn pen_actor(mount: &Mount, cell: i32) -> retro_protocol::map::Actor {
    let sprite = if mount.color == 88 { 7005 } else { 7002 };
    let owner = if mount.owner.is_empty() { retro_game::texts::PEN_NO_OWNER } else { mount.owner.as_str() };
    retro_protocol::map::Actor {
        fields: vec![
            cell.to_string(),
            "1".into(),
            "0".into(),
            mount.id.to_string(),
            mount.name.clone(),
            "-9".into(),
            format!("{sprite}^{}", mount.size),
            owner.to_owned(),
            mount.level.to_string(),
            mount.color.to_string(),
        ],
    }
}

/// Tells what the wild mounts that left their pens left behind: the map sees the mount go (`GM|-`), and the character that
/// raised it, when it is in the game, hears that the mount went (`Im0111` with the coordinates of the map, `Ee-` and `Ef-`).
pub fn tell_departures(
    presence: &crate::presence::Presence,
    characters: &crate::characters::Characters,
    left: &[Departure],
) {
    use retro_protocol::{map::ActorChange, ServerMessage};
    for d in left {
        presence.send_to_map(d.map, None, ServerMessage::MapActors(vec![ActorChange::Leave(i64::from(d.mount))]));
        let Some(owner) = characters.named(&d.owner) else { continue };
        let at = presence.map_positions.get(&d.map).map_or_else(String::new, |p| format!("~{},{}", p.x, p.y));
        let notice = ServerMessage::Info { code: "0111".into(), params: Some(at) };
        presence.send_to_player(owner.id, notice);
        presence.send_to_player(owner.id, ServerMessage::StableEntry { kind: '-', text: d.mount.to_string() });
        presence.send_to_player(owner.id, ServerMessage::PenEntry { kind: '-', text: d.mount.to_string() });
    }
}

/// The work of the clock (spec 52 §7.5): each hour every mount rests; each `GRAZE_EVERY_MS` every mount out in a pen passes
/// over an object of its paddock and the mounts that can mate do. Returns the objects that wore, for the map to be told.
pub fn tick(
    mounts: &mut Mounts,
    schedule: &mut Schedule,
    now_ms: i64,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> Vec<Changed> {
    let hour = now_ms / HOUR_MS;
    if schedule.rested_hour == 0 {
        schedule.rested_hour = hour;
    } else if hour > schedule.rested_hour {
        for _ in schedule.rested_hour..hour {
            rest_all(mounts);
        }
        schedule.rested_hour = hour;
    }
    let mut out = Vec::new();
    if now_ms - schedule.grazed_at < GRAZE_EVERY_MS {
        return out;
    }
    schedule.grazed_at = now_ms;
    for map in mounts.raising_maps() {
        for id in mounts.raising_ids(map) {
            if let Some((cell, object, _)) = graze(mounts, map, id, roll) {
                out.push((map, cell, object));
            }
        }
        let wild: Vec<(u32, String)> = mounts
            .raising_ids(map)
            .into_iter()
            .filter_map(|id| mounts.get(id).filter(|m| m.savage).map(|m| (id, m.owner.clone())))
            .collect();
        pair_up(mounts, map, now_ms);
        for (mount, owner) in wild {
            if mounts.get(mount).is_some_and(|m| !m.raising) {
                schedule.left.push(Departure { map, mount, owner });
            }
        }
    }
    out
}

/// The mounts out in the pens each walk a few cells, on the same beat as they graze. `start_and_door` gives, for the paddock
/// of a map, the cell its mounts start on and its door; `grid_of` the grid of the map; `roll(lo, hi)` draws the direction.
/// Returns the movement notices with the map that hears each. A mount on a map without a grid or paddock stays.
pub fn walk_pens(
    mounts: &mut Mounts,
    schedule: &mut Schedule,
    now_ms: i64,
    grid_of: &dyn Fn(u32) -> Option<retro_game::grid::Grid>,
    start_and_door: &dyn Fn(u32) -> Option<(i32, i32)>,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> Vec<(u32, retro_protocol::ServerMessage)> {
    use retro_protocol::path::{encode_cell, MovePath};
    let mut out = Vec::new();
    if now_ms - schedule.walked_at < GRAZE_EVERY_MS {
        return out;
    }
    schedule.walked_at = now_ms;
    for map in mounts.raising_maps() {
        let (Some(grid), Some((start, door))) = (grid_of(map), start_and_door(map)) else { continue };
        let objects = mounts.park(map).map(|p| p.objects.clone()).unwrap_or_default();
        for id in mounts.raising_ids(map) {
            let direction = WALK_DIRECTIONS[usize::try_from(roll(0, 3)).unwrap_or(0).min(3)];
            let action = u32::try_from(now_ms / 1000 % 1_000_000).unwrap_or(0);
            let Some(from) = mounts.get(id).map(|m| m.pen_cell.unwrap_or(start)) else { continue };
            let (cell, object_ahead, path) = walk_target(&grid, from, direction, door, &objects);
            let notice = if cell == from {
                None
            } else {
                MovePath::read(&format!("a{}{path}", encode_cell(retro_protocol::ids::CellId(from as u16))))
                    .ok()
                    .map(|path| retro_protocol::ServerMessage::Movement { action, actor: i64::from(id), path })
            };
            // The mount uses the object of the next cell from the cell before it, and the walk ends there.
            if let Some(object_cell) = object_ahead {
                if let Some((mount, park)) = mounts.get_mount_and_park_mut(id, map) {
                    if let Some(object) = park.objects.get_mut(&object_cell) {
                        let _ = mount.use_object(object);
                    }
                }
            }
            if cell != from {
                if let Some(mount) = mounts.get_mut(id) {
                    mount.pen_cell = Some(cell);
                }
                if let Some(notice) = notice {
                    out.push((map, notice));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
