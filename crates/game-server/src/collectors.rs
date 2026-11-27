//! Collectors (percepteurs, spec 53 §3): the ones guilds have put on the maps, what each one holds, and the wait before a
//! map takes a new one. Pure state: the session reads the characters and the guild and writes the messages.

use crate::guilds::{to_base36, Guild};
use crate::items::ItemTable;
use std::collections::{BTreeMap, HashMap};

/// The number of the first collector actor: the actors of collectors count down from here (`-10000`, `-10001`, ...).
pub const FIRST_ACTOR: i64 = -10_000;
/// The wait before a map takes a new collector, in milliseconds per guild level: ten minutes.
pub const WAIT_PER_LEVEL_MS: u64 = 600_000;
/// The orientation a collector is put with.
pub const ORIENTATION: u8 = 3;

/// One collector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collector {
    /// Its place in the order they were put (the actor number is `FIRST_ACTOR` minus it).
    pub number: u32,
    pub map: u32,
    pub cell: i32,
    pub guild: u32,
    /// The two numbers of its name (the client draws a name from them).
    pub name: (u32, u32),
    pub placed_by: String,
    /// Milliseconds since the epoch.
    pub placed_at: u64,
    pub kamas: u64,
    pub xp: u64,
    pub items: Vec<(u32, u32)>,
}

impl Collector {
    /// The number of its actor on the map.
    pub fn actor_id(&self) -> i64 {
        FIRST_ACTOR - i64::from(self.number)
    }

    /// Its name as the client reads it: the two numbers in base 36.
    pub fn full_name(&self) -> String {
        format!("{},{}", to_base36(u64::from(self.name.0)), to_base36(u64::from(self.name.1)))
    }

    /// The pods of what it holds.
    pub fn pods(&self, items: &ItemTable) -> u64 {
        self.items
            .iter()
            .map(|(model, quantity)| items.get(*model).map_or(0, |m| u64::from(m.weight)) * u64::from(*quantity))
            .sum()
    }

    /// Takes what a won fight gave it (spec 53 §3.4): the experience and the kamas, and each item that still fits in the
    /// pods the guild allows (an item that would fill them is left out).
    pub fn take(&mut self, xp: u64, kamas: u64, items: &[(u32, u32)], max_pods: u64, table: &ItemTable) {
        self.xp += xp;
        self.kamas += kamas;
        if self.pods(table) >= max_pods {
            return;
        }
        for &(model, quantity) in items {
            let weight = table.get(model).map_or(0, |m| u64::from(m.weight));
            if self.pods(table) + weight * u64::from(quantity) >= max_pods {
                continue;
            }
            match self.items.iter_mut().find(|(m, _)| *m == model) {
                Some((_, held)) => *held += quantity,
                None => self.items.push((model, quantity)),
            }
        }
    }

    /// The map actor of the collector (`GM` item): cell, orientation, bonus, number, name, kind -6, the sprite, the level
    /// of its guild, the guild and its emblem.
    pub fn actor(&self, guild: &Guild) -> retro_protocol::map::Actor {
        retro_protocol::map::Actor {
            fields: vec![
                self.cell.to_string(),
                ORIENTATION.to_string(),
                "0".into(),
                self.actor_id().to_string(),
                self.full_name(),
                "-6".into(),
                "6000^100".into(),
                guild.level.to_string(),
                guild.name.clone(),
                guild.emblem.clone(),
            ],
        }
    }
}

/// Why a collector is not put.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceRefusal {
    /// The map has one already (`Im1168;1`).
    MapTaken,
    /// The guild has all the collectors it may have.
    Limit,
    /// The map must wait: the minutes left (`Im1167;<minutes>`).
    Wait(u64),
}

/// The collectors of the server and the maps that must wait.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Collectors {
    list: BTreeMap<u32, Collector>,
    /// map -> milliseconds since the epoch the wait counts from.
    waits: HashMap<u32, u64>,
}

impl Collectors {
    pub fn on_map(&self, map: u32) -> Option<&Collector> {
        self.list.values().find(|c| c.map == map)
    }

    pub fn on_map_mut(&mut self, map: u32) -> Option<&mut Collector> {
        self.list.values_mut().find(|c| c.map == map)
    }

    pub fn by_actor(&self, actor: i64) -> Option<&Collector> {
        self.list.values().find(|c| c.actor_id() == actor)
    }

    pub fn of_guild(&self, guild: u32) -> impl Iterator<Item = &Collector> {
        self.list.values().filter(move |c| c.guild == guild)
    }

    pub fn count_of(&self, guild: u32) -> usize {
        self.of_guild(guild).count()
    }

    pub fn all(&self) -> impl Iterator<Item = &Collector> {
        self.list.values()
    }

    /// Whether `guild` may put a collector on `map` at `now_ms` (spec 53 §3.2), in the order the game asks: the map has
    /// none, the guild has room, the map does not wait. `level` is the level of the guild and `allowed` how many it may
    /// have.
    pub fn may_place(&self, guild: u32, level: u32, allowed: u32, map: u32, now_ms: u64) -> Result<(), PlaceRefusal> {
        if self.on_map(map).is_some() {
            return Err(PlaceRefusal::MapTaken);
        }
        if self.count_of(guild) >= allowed as usize {
            return Err(PlaceRefusal::Limit);
        }
        if let Some(since) = self.waits.get(&map) {
            let total = WAIT_PER_LEVEL_MS * u64::from(level);
            let passed = now_ms.saturating_sub(*since);
            if passed < total {
                return Err(PlaceRefusal::Wait((total - passed) / 1000 / 60));
            }
        }
        Ok(())
    }

    /// Puts a collector (the checks are `may_place`'s) and starts the wait of the map. Returns it.
    pub fn place(&mut self, collector: Collector) -> &Collector {
        self.waits.insert(collector.map, collector.placed_at);
        let number = collector.number;
        self.list.insert(number, collector);
        &self.list[&number]
    }

    /// The number the next collector gets: one after the highest.
    pub fn next_number(&self) -> u32 {
        self.list.keys().next_back().map_or(0, |last| last + 1)
    }

    /// Takes a collector off its map. The map waits from the time it was put, unless it already waits (spec 53 §3.3).
    pub fn remove(&mut self, number: u32) -> Option<Collector> {
        let collector = self.list.remove(&number)?;
        self.waits.entry(collector.map).or_insert(collector.placed_at);
        Some(collector)
    }

    /// Takes all the collectors of a guild off the maps (a guild that no longer exists). Returns them.
    pub fn remove_guild(&mut self, guild: u32) -> Vec<Collector> {
        let numbers: Vec<u32> = self.of_guild(guild).map(|c| c.number).collect();
        numbers.into_iter().filter_map(|n| self.remove(n)).collect()
    }

    pub fn rows(&self) -> Vec<store::guilds::CollectorRow> {
        self.list
            .values()
            .map(|c| store::guilds::CollectorRow {
                id: c.number,
                map: c.map,
                cell: c.cell,
                guild: c.guild,
                name: c.name,
                placed_by: c.placed_by.clone(),
                placed_at: c.placed_at,
                kamas: c.kamas,
                xp: c.xp,
                items: c.items.clone(),
            })
            .collect()
    }

    pub fn from_rows(rows: &[store::guilds::CollectorRow]) -> Collectors {
        let list = rows
            .iter()
            .map(|r| {
                let collector = Collector {
                    number: r.id,
                    map: r.map,
                    cell: r.cell,
                    guild: r.guild,
                    name: r.name,
                    placed_by: r.placed_by.clone(),
                    placed_at: r.placed_at,
                    kamas: r.kamas,
                    xp: r.xp,
                    items: r.items.clone(),
                };
                (r.id, collector)
            })
            .collect();
        Collectors { list, waits: HashMap::new() }
    }

    /// The text of `gITM` after the tag: one entry per collector of the guild, the first one marked with `+`; `null`
    /// when it has none. `coordinates` gives the map's (x, y); `nick` the guild's wait per level is in the next-harvest
    /// field.
    pub fn panel(&self, guild: &Guild, coordinates: impl Fn(u32) -> (i32, i32)) -> String {
        let entries: Vec<String> = self
            .of_guild(guild.id)
            .map(|c| {
                let (x, y) = coordinates(c.map);
                format!(
                    "{};{},{},{},,-1,{};{},{},{};0;0;45000;7;",
                    c.actor_id(),
                    c.full_name(),
                    c.placed_by,
                    c.placed_at,
                    c.placed_at + u64::from(guild.level) * WAIT_PER_LEVEL_MS,
                    to_base36(u64::from(c.map)),
                    x,
                    y,
                )
            })
            .collect();
        if entries.is_empty() {
            return "null".into();
        }
        format!("+{}", entries.join("|"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collector(number: u32, map: u32, guild: u32) -> Collector {
        Collector {
            number,
            map,
            cell: 300,
            guild,
            name: (14, 26),
            placed_by: "Mestre".into(),
            placed_at: 1_000_000,
            kamas: 0,
            xp: 0,
            items: Vec::new(),
        }
    }

    fn table() -> ItemTable {
        ItemTable::parse("312:10:1:40:5::\n313:10:1:100:5::\n").unwrap()
    }

    #[test]
    fn a_collector_has_a_negative_actor_a_base_36_name_and_the_panel_of_its_guild() {
        let c = collector(2, 7411, 1);
        assert_eq!((c.actor_id(), c.full_name()), (-10_002, "e,q".to_owned()));
        let mut all = Collectors::default();
        assert_eq!(all.next_number(), 0);
        all.place(collector(0, 7411, 1));
        all.place(collector(1, 7412, 1));
        assert_eq!(all.next_number(), 2);
        let mut guild = crate::guilds::Guilds::default();
        guild.create(retro_protocol::ids::CharacterId(1), "Bloco", [1, 2, 3, 4], 0).unwrap();
        let guild = guild.get(1).unwrap().clone();
        let panel = all.panel(&guild, |_| (5, -3));
        assert_eq!(
            panel,
            "+-10000;e,q,Mestre,1000000,,-1,1600000;5pv,5,-3;0;0;45000;7;|-10001;e,q,Mestre,1000000,,-1,1600000;5pw,5,-3;0;0;45000;7;"
        );
        assert_eq!(Collectors::default().panel(&guild, |_| (0, 0)), "null");
    }

    #[test]
    fn a_map_takes_one_collector_a_guild_only_as_many_as_allowed_and_a_taken_off_map_waits() {
        let mut all = Collectors::default();
        assert_eq!(all.may_place(1, 3, 1, 7411, 0), Ok(()));
        all.place(collector(0, 7411, 1));
        assert_eq!(all.may_place(2, 3, 5, 7411, 0), Err(PlaceRefusal::MapTaken));
        assert_eq!(all.may_place(1, 3, 1, 7412, 0), Err(PlaceRefusal::Limit));
        assert_eq!(all.may_place(1, 3, 2, 7412, 0), Ok(()));
        // taken off: the map waits ten minutes per guild level from when it was put
        all.remove(0).unwrap();
        // 1_000_000 ms is when it was put; 30 minutes is the wait for level 3
        assert_eq!(all.may_place(1, 3, 2, 7411, 1_000_000 + 60_000), Err(PlaceRefusal::Wait(29)));
        assert_eq!(all.may_place(1, 3, 2, 7411, 1_000_000 + 30 * 60_000), Ok(()));
    }

    #[test]
    fn what_a_collector_takes_stops_at_the_pods_the_guild_allows() {
        let mut c = collector(0, 7411, 1);
        let table = table();
        c.take(5, 20, &[(312, 3), (313, 2)], 1000, &table);
        assert_eq!((c.xp, c.kamas), (5, 20));
        assert_eq!(c.items, vec![(312, 3), (313, 2)]);
        assert_eq!(c.pods(&table), 320);
        // the same item adds to the stack; one that would fill the pods is left out; a full collector takes none
        c.take(0, 0, &[(312, 1), (313, 8)], 1100, &table);
        assert_eq!(c.items, vec![(312, 4), (313, 2)], "eight more of 100 would reach 1160, over 1100");
        c.take(0, 0, &[(312, 1)], 360, &table);
        assert_eq!(c.items, vec![(312, 4), (313, 2)], "already at the most");
    }

    #[test]
    fn the_rows_of_the_store_come_back_as_they_were() {
        let mut all = Collectors::default();
        let mut c = collector(4, 7411, 1);
        c.items = vec![(312, 2)];
        c.kamas = 9;
        all.place(c);
        assert_eq!(Collectors::from_rows(&all.rows()).rows(), all.rows());
    }
}
