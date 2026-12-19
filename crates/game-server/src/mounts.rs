//! Mounts (spec 52 §2): the state of a mount, its numbers by color and level, its packet, riding, and the share of the
//! experience of a fight. Pure: the caller gives the clock and the dice.

use crate::mount_colors::{GENERATIONS, STATS};
use retro_protocol::ids::CharacterId;
use std::collections::{BTreeMap, BTreeSet};

/// The lowest character level that rides.
pub const RIDE_LEVEL: u32 = 60;
/// The highest level of a mount.
pub const MAX_LEVEL: u32 = 100;
/// The most tired a mount gets.
pub const MAX_FATIGUE: i32 = 240;
/// The most experience a character gives to its mount, in percent.
pub const MAX_SHARE: u32 = 90;
/// The most mounts a player keeps in a stable (spec 52 §5.4).
pub const STABLE_SIZE: usize = 100;
const HOUR_MS: i64 = 3_600_000;

/// The generation of a color (1 when the color is not in the table).
pub fn generation(color: u32) -> u32 {
    GENERATIONS.iter().find(|(c, _)| *c == color).map_or(1, |(_, g)| *g)
}

/// The characteristics a color gives at a level: (effect, value), in ascending effect order, values above zero only.
pub fn stats(color: u32, level: u32) -> Vec<(u32, i64)> {
    let Some((_, rules)) = STATS.iter().find(|(c, _)| *c == color) else { return Vec::new() };
    let mut out: BTreeMap<u32, i64> = BTreeMap::new();
    for (effect, rule) in *rules {
        *out.entry(*effect).or_insert(0) += rule.at(i64::from(level));
    }
    out.into_iter().filter(|(_, v)| *v > 0).collect()
}

/// The experience table: the floor of `level` and its ceiling (the ceiling of the highest level is its own).
fn table(index: u32) -> u64 {
    if index == 0 {
        0
    } else {
        125 * u64::from(index + 1) * u64::from(index + 2) + 250
    }
}

pub fn xp_floor(level: u32) -> u64 {
    table(level.clamp(1, MAX_LEVEL) - 1)
}

pub fn xp_ceiling(level: u32) -> u64 {
    table(level.clamp(1, MAX_LEVEL).min(MAX_LEVEL - 1))
}

/// The energy cost of riding for a given tiredness.
pub fn ride_cost(fatigue: i32) -> i32 {
    match fatigue {
        i32::MIN..=170 => 4,
        171..=179 => 5,
        180..=199 => 6,
        200..=209 => 7,
        210..=219 => 8,
        220..=229 => 10,
        230..=240 => 12,
        _ => 10,
    }
}

/// One mount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    pub id: u32,
    pub owner: String,
    pub color: u32,
    pub sex: u8,
    pub name: String,
    pub level: u32,
    pub exp: u64,
    pub fatigue: i32,
    pub energy: i32,
    pub maturity: i32,
    pub love: i32,
    pub endurance: i32,
    pub state: i32,
    pub reproduction: i32,
    pub size: u32,
    pub savage: bool,
    pub ancestors: String,
    pub capacities: Vec<u32>,
    pub equipped: bool,
    /// The map of the paddock whose stable holds the mount (spec 52 §5); None when carried or in a certificate.
    pub stable: Option<u32>,
    /// The mount is out in the pen of the paddock of `stable`, breeding (spec 52 §7), not in its stable.
    pub raising: bool,
    /// The milliseconds of the date the gestation began (the mount is a pregnant female), None without one.
    pub fecundated: Option<i64>,
    /// The mate of the gestation.
    pub couple: Option<u32>,
    /// The cell the mount stands on while it walks in the pen; None before it walked (it starts on the cell of the paddock).
    /// Kept in memory only: a restart puts the mounts back on their start cell.
    pub pen_cell: Option<i32>,
}

/// What riding (or getting off) did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ride {
    /// The mount is not ready to be ridden (`ReEr`).
    NotMountable,
    /// Too tired for the cost (`Im1113`).
    Tired,
    /// The state changed; with `exhausted` the energy ran out (`Im1114` and nothing more).
    Changed { riding: bool, exhausted: bool },
}

impl Mount {
    /// A new mount of `color` for `owner`; `sex` is 0 or 1 (the caller draws it with the same chance).
    pub fn new(id: u32, owner: &str, color: u32, sex: u8, savage: bool) -> Self {
        Mount {
            id,
            owner: owner.to_owned(),
            color,
            sex,
            name: "SansNom".to_owned(),
            level: 1,
            exp: 0,
            fatigue: 0,
            energy: 0,
            maturity: 0,
            love: 0,
            endurance: 0,
            state: 0,
            reproduction: if color == 75 || color == 88 { -1 } else { 0 },
            size: 100,
            savage,
            ancestors: vec!["?"; 14].join(","),
            capacities: Vec::new(),
            equipped: false,
            stable: None,
            raising: false,
            fecundated: None,
            couple: None,
            pen_cell: None,
        }
    }

    /// What a rider on this mount shows to the others (the mount field of its actor): the color of the mount and, when the
    /// mount has the capacity of wearing the colors of its rider (9), the three colors of the rider.
    pub fn rider_look(&self, colors: &[retro_protocol::ids::Color; 3]) -> String {
        if self.capacities.contains(&9) {
            format!("{},{},{},{}", self.color, colors[0].decimal(), colors[1].decimal(), colors[2].decimal())
        } else {
            self.color.to_string()
        }
    }

    pub fn max_pods(&self) -> i64 {
        let g = i64::from(generation(self.color));
        100 + 50 * g - 1 + (5 + 5 * (g / 2)) * i64::from(self.level)
    }

    pub fn max_energy(&self) -> i32 {
        let g = generation(self.color) as i32;
        1000 + 100 * g - 1 + 10 + 5 * (g / 2)
    }

    pub fn max_maturity(&self) -> i32 {
        generation(self.color) as i32 * 1000
    }

    /// 1 when the mount can be ridden (a young one of size 50 grows to 100 on the way), else 0.
    pub fn mountable(&mut self) -> u32 {
        if self.maturity < self.max_maturity() || self.fatigue == MAX_FATIGUE || self.savage {
            return 0;
        }
        if self.size == 50 {
            self.size = 100;
        }
        1
    }

    pub fn fecund(&self) -> u32 {
        let ready = self.reproduction != -1
            && self.love >= 7500
            && self.endurance >= 7500
            && self.maturity == self.max_maturity()
            && (self.savage || self.level >= 5);
        if ready {
            10
        } else {
            0
        }
    }

    /// Puts the mount at its best: the highest level, all the love and endurance, full energy and full maturity (the
    /// mount a certificate won in a fight carries).
    pub fn to_max(&mut self) {
        self.add_xp(xp_floor(MAX_LEVEL));
        self.love = 10_000;
        self.endurance = 10_000;
        self.energy = self.max_energy();
        self.maturity = self.max_maturity();
    }

    /// Adds experience; the level goes up while the experience reaches the ceiling of the level.
    pub fn add_xp(&mut self, amount: u64) {
        self.exp += amount;
        while self.exp >= xp_ceiling(self.level) && self.level < MAX_LEVEL {
            self.level += 1;
        }
    }

    /// The packet of the mount (spec 52 §2.3). `fecundated` is the date of the gestation in milliseconds, -1 for none.
    pub fn parse(&mut self, now: i64, fecundated: i64) -> String {
        let capacities = if self.capacities.is_empty() {
            "0".to_owned()
        } else {
            self.capacities.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
        };
        let stats: Vec<String> =
            stats(self.color, self.level).iter().map(|(e, v)| format!("{e:x}#{v:x}#0#0")).collect();
        let hours = if fecundated == -1 { -1 } else { (now - fecundated) / HOUR_MS + 1 };
        let mountable = self.mountable();
        format!(
            "{}:{}:{}:,,{}:{}:{}:{},{},{}:{}:{}:{}:{}:{},10000:{},{}:{},{}:{},-10000,10000:{},10000:{}:{}:{}:{},240:{},20:",
            self.id,
            self.color,
            self.ancestors,
            capacities,
            self.name,
            self.sex,
            self.exp,
            xp_floor(self.level),
            xp_ceiling(self.level),
            self.level,
            mountable,
            self.max_pods(),
            u8::from(self.savage),
            self.endurance,
            self.maturity,
            self.max_maturity(),
            self.energy,
            self.max_energy(),
            self.state,
            self.love,
            hours,
            self.fecund(),
            stats.join(","),
            self.fatigue,
            self.reproduction,
        )
    }

    /// The packet of the mount with its own gestation date.
    pub fn packet(&mut self, now: i64) -> String {
        let date = self.fecundated.unwrap_or(-1);
        self.parse(now, date)
    }

    /// Rides or gets off (spec 52 §2.5, steps 2 to 6). `riding` is the state now.
    pub fn toggle(&mut self, riding: bool) -> Ride {
        if !riding && self.mountable() == 0 {
            return Ride::NotMountable;
        }
        let cost = ride_cost(self.fatigue);
        if self.energy < cost {
            return Ride::Tired;
        }
        if !riding {
            self.energy -= cost;
        }
        let exhausted = self.energy <= 0;
        if exhausted {
            self.energy = 0;
        }
        Ride::Changed { riding: !riding, exhausted }
    }

    pub fn from_row(r: &store::MountRow) -> Self {
        Mount {
            id: r.id,
            owner: r.owner.clone(),
            color: r.color,
            sex: r.sex,
            name: r.name.clone(),
            level: r.level,
            exp: r.exp,
            fatigue: r.fatigue,
            energy: r.energy,
            maturity: r.maturity,
            love: r.love,
            endurance: r.endurance,
            state: r.state,
            reproduction: r.reproduction,
            size: r.size,
            savage: r.savage,
            ancestors: r.ancestors.clone(),
            capacities: r.capacities.clone(),
            equipped: r.equipped,
            stable: r.stable,
            raising: r.raising,
            fecundated: (r.fecundated >= 0).then_some(r.fecundated),
            couple: u32::try_from(r.couple).ok(),
            pen_cell: None,
        }
    }

    pub fn to_row(&self) -> store::MountRow {
        store::MountRow {
            id: self.id,
            owner: self.owner.clone(),
            color: self.color,
            sex: self.sex,
            name: self.name.clone(),
            level: self.level,
            exp: self.exp,
            fatigue: self.fatigue,
            energy: self.energy,
            maturity: self.maturity,
            love: self.love,
            endurance: self.endurance,
            state: self.state,
            reproduction: self.reproduction,
            size: self.size,
            savage: self.savage,
            ancestors: self.ancestors.clone(),
            capacities: self.capacities.clone(),
            equipped: self.equipped,
            stable: self.stable,
            raising: self.raising,
            fecundated: self.fecundated.unwrap_or(-1),
            couple: self.couple.map_or(-1, i64::from),
        }
    }
}

/// The experience of a won fight when the character rides (spec 52 §2.6): what the mount gets and what is left for the
/// character.
pub fn fight_share(xp: u64, share: u32, character_level: u32, mount_level: u32) -> (u64, u64) {
    let p = f64::from(share.min(MAX_SHARE)) / 100.0 + 0.2;
    let k = match character_level.abs_diff(mount_level) {
        0..=9 => 0.1,
        10..=19 => 0.08,
        20..=29 => 0.06,
        30..=39 => 0.04,
        40..=49 => 0.03,
        50..=59 => 0.02,
        60..=69 => 0.015,
        _ => 0.01,
    };
    let xp_f = xp as f64;
    let mount = (xp_f * p * k).round() as u64;
    let left = if p > 0.2 { (xp_f - xp_f * (p - 0.2)) as u64 } else { xp };
    (mount, left)
}

/// The mounts of the world and who is riding.
#[derive(Debug, Default, Clone)]
pub struct Mounts {
    all: BTreeMap<u32, Mount>,
    riding: BTreeSet<String>,
    /// What the players changed in each paddock, by map (spec 52 §7); not stored yet.
    parks: BTreeMap<u32, crate::breeding::ParkState>,
}

impl Mounts {
    pub fn from_rows(rows: &[store::MountRow]) -> Self {
        Mounts { all: rows.iter().map(|r| (r.id, Mount::from_row(r))).collect(), ..Mounts::default() }
    }

    pub fn rows(&self) -> Vec<store::MountRow> {
        self.all.values().map(Mount::to_row).collect()
    }

    pub fn get(&self, id: u32) -> Option<&Mount> {
        self.all.get(&id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Mount> {
        self.all.get_mut(&id)
    }

    /// The mount the character carries.
    pub fn equipped_of(&self, owner: &str) -> Option<&Mount> {
        self.all.values().find(|m| m.owner == owner && m.equipped)
    }

    pub fn equipped_of_mut(&mut self, owner: &str) -> Option<&mut Mount> {
        self.all.values_mut().find(|m| m.owner == owner && m.equipped)
    }

    /// The mounts of `owner` in the stable of the paddock of `map`, by number.
    pub fn stabled(&self, owner: &str, map: u32) -> Vec<&Mount> {
        self.all.values().filter(|m| m.owner == owner && m.stable == Some(map) && !m.raising).collect()
    }

    /// The mounts of `owner` out in the pen of the paddock of `map`, by number.
    pub fn raised(&self, owner: &str, map: u32) -> Vec<&Mount> {
        self.all.values().filter(|m| m.owner == owner && m.stable == Some(map) && m.raising).collect()
    }

    /// The numbers of every mount out in the pen of the paddock of `map`.
    pub fn raising_ids(&self, map: u32) -> Vec<u32> {
        self.all.values().filter(|m| m.stable == Some(map) && m.raising).map(|m| m.id).collect()
    }

    /// How many mounts of anybody are in the paddock of `map`, in its stable or out in its pen.
    pub fn in_park(&self, map: u32) -> usize {
        self.all.values().filter(|m| m.stable == Some(map)).count()
    }

    /// What the players changed in the paddock of `map` (nothing before the first change).
    pub fn park(&self, map: u32) -> Option<&crate::breeding::ParkState> {
        self.parks.get(&map)
    }

    /// How many paddocks the guild owns.
    pub fn parks_of_guild(&self, guild: u32) -> usize {
        self.parks.values().filter(|p| p.guild == Some(guild)).count()
    }

    /// The maps whose paddock has a pen with mounts out in it.
    pub fn raising_maps(&self) -> Vec<u32> {
        let maps: BTreeSet<u32> = self.all.values().filter(|m| m.raising).filter_map(|m| m.stable).collect();
        maps.into_iter().collect()
    }

    /// The paddocks the players changed, as rows for the store (an untouched paddock has no row).
    pub fn park_rows(&self) -> Vec<store::paddocks::PaddockRow> {
        self.parks
            .iter()
            .filter(|(_, p)| **p != crate::breeding::ParkState::default())
            .map(|(&map, p)| store::paddocks::PaddockRow {
                map,
                owner: p.owner.map(|o| o.0),
                guild: p.guild,
                price: p.price,
                objects: p
                    .objects
                    .iter()
                    .map(|(&cell, o)| store::paddocks::ObjectRow {
                        cell,
                        model: o.model,
                        owner: o.owner.0,
                        durability: o.durability,
                        max: o.max,
                    })
                    .collect(),
            })
            .collect()
    }

    /// Takes the paddocks back from the rows the store kept.
    pub fn restore_parks(&mut self, rows: &[store::paddocks::PaddockRow]) {
        self.parks = rows
            .iter()
            .map(|r| {
                let objects = r
                    .objects
                    .iter()
                    .map(|o| {
                        let object = crate::breeding::ParkObject {
                            model: o.model,
                            owner: CharacterId(o.owner),
                            durability: o.durability,
                            max: o.max,
                        };
                        (o.cell, object)
                    })
                    .collect();
                let state = crate::breeding::ParkState {
                    owner: r.owner.map(CharacterId),
                    guild: r.guild,
                    price: r.price,
                    objects,
                };
                (r.map, state)
            })
            .collect();
    }

    pub fn park_mut(&mut self, map: u32) -> &mut crate::breeding::ParkState {
        self.parks.entry(map).or_default()
    }

    /// Returns a mutable reference to a mount and a mutable reference to a park state at the same time.
    pub fn get_mount_and_park_mut(
        &mut self,
        mount_id: u32,
        map: u32,
    ) -> Option<(&mut Mount, &mut crate::breeding::ParkState)> {
        let mount = self.all.get_mut(&mount_id)?;
        let park = self.parks.entry(map).or_default();
        Some((mount, park))
    }

    /// The mounts the paddocks hold, to give each one the hour of rest.
    pub fn all_mut(&mut self) -> impl Iterator<Item = &mut Mount> {
        self.all.values_mut()
    }

    /// Whether a mount is a certificate's: neither carried, nor in a stable (and not a wild father that left a pen).
    pub fn in_certificate(&self, id: u32) -> bool {
        self.all.get(&id).is_some_and(|m| !m.equipped && m.stable.is_none() && !m.owner.is_empty())
    }

    /// The numbers of every mount of the paddock of `map`, in its stable or out in its pen.
    pub fn in_park_ids(&self, map: u32) -> Vec<u32> {
        self.all.values().filter(|m| m.stable == Some(map)).map(|m| m.id).collect()
    }

    /// Two different mounts at once.
    pub fn get_two_mut(&mut self, a: u32, b: u32) -> Option<[&mut Mount; 2]> {
        let (mut first, mut second) = (None, None);
        for (id, m) in &mut self.all {
            if *id == a {
                first = Some(m);
            } else if *id == b {
                second = Some(m);
            }
        }
        Some([first?, second?])
    }

    pub fn next_id(&self) -> u32 {
        self.all.keys().next_back().map_or(1, |k| k + 1)
    }

    pub fn insert(&mut self, mount: Mount) {
        self.all.insert(mount.id, mount);
    }

    pub fn remove(&mut self, id: u32) -> Option<Mount> {
        self.all.remove(&id)
    }

    pub fn is_riding(&self, owner: &str) -> bool {
        self.riding.contains(owner)
    }

    pub fn set_riding(&mut self, owner: &str, riding: bool) {
        if riding {
            self.riding.insert(owner.to_owned());
        } else {
            self.riding.remove(owner);
        }
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}

#[cfg(test)]
mod tests;
