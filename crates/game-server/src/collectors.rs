//! Collectors (percepteurs, spec 53 §3): the ones guilds have put on the maps, what each one holds, and the wait before a
//! map takes a new one. Pure state: the session reads the characters and the guild and writes the messages.

use crate::guilds::{to_base36, Guild};
use crate::items::ItemTable;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The number of the first collector actor: the actors of collectors count down from here (`-10000`, `-10001`, ...).
pub const FIRST_ACTOR: i64 = -10_000;
/// The wait before a map takes a new collector, in milliseconds per guild level: ten minutes.
pub const WAIT_PER_LEVEL_MS: u64 = 600_000;
/// The maps of the arenas: the game takes no collector there (spec 53 §6.2).
pub const ARENA_MAPS: [u32; 8] = [10131, 10132, 10133, 10134, 10135, 10136, 10137, 10138];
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

    /// What an exchange withdraws of an item: up to `quantity` of `model` (the quantity is cut at what it holds). Returns
    /// the quantity taken, what is left, and the quantity the registry of the notice shows (spec 53 §4.2: what is left
    /// when something is left, else what there was).
    pub fn withdraw(&mut self, model: u32, quantity: u32) -> Option<(u32, u32, u32)> {
        let k = self.items.iter().position(|(m, _)| *m == model)?;
        let held = self.items[k].1;
        let taken = quantity.min(held);
        if taken == 0 {
            return None;
        }
        let left = held - taken;
        if left == 0 {
            self.items.remove(k);
        } else {
            self.items[k].1 = left;
        }
        Some((taken, left, if left > 0 { left } else { held }))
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

/// Reads the subarea of each map from the language file of the pack (the `lang` JSON): map to subarea. No path or no file
/// means no subarea data, and then the one-per-subarea limit never refuses (spec 53 §6.2).
pub fn load_map_subareas(path: Option<&std::path::Path>) -> Result<BTreeMap<u32, u32>, String> {
    let Some(path) = path.filter(|p| p.exists()) else {
        return Ok(BTreeMap::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let lang = retro_data::destination::lang_from_json(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let maps = retro_data::typed_lang::Maps::read(&lang);
    Ok(maps.maps.values().map(|m| (m.id, m.subarea)).collect())
}

/// The file of the positions of the maps (spec 46 §31): one `map:x:y:subarea` line per map.
pub const MAP_POSITIONS: &str = "mapas-posicao.txt";

/// Where a map stands on the world grid and the subarea it belongs to (0: none), read from the dump by the importer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapPosition {
    pub x: i32,
    pub y: i32,
    pub subarea: u32,
}

/// Parses the text of the positions file. A line that does not read refuses the file; a map given twice keeps the first.
pub fn parse_map_positions(text: &str) -> Result<BTreeMap<u32, MapPosition>, String> {
    let mut out = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || format!("line {}: not `map:x:y:subarea`", n + 1);
        let parts: Vec<&str> = line.split(':').collect();
        let [map, x, y, subarea] = parts[..] else { return Err(bad()) };
        let (Ok(map), Ok(x), Ok(y), Ok(subarea)) = (map.parse(), x.parse(), y.parse(), subarea.parse()) else {
            return Err(bad());
        };
        out.entry(map).or_insert(MapPosition { x, y, subarea });
    }
    Ok(out)
}

/// Reads the positions of the maps from the folder; without a folder or a file there is no data (and then the collector
/// limit per subarea never refuses, `LISTMAP` lists nothing and the notices give the zaap coordinates only).
pub fn load_map_positions(dir: Option<&std::path::Path>) -> Result<BTreeMap<u32, MapPosition>, String> {
    let Some(path) = dir.map(|d| d.join(MAP_POSITIONS)).filter(|p| p.exists()) else {
        return Ok(BTreeMap::new());
    };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_map_positions(&text).map_err(|e| format!("{MAP_POSITIONS}: {e}"))
}

/// The subarea of each map that has one (a subarea of 0 is none): what `Collectors::subarea_taken` asks for.
pub fn subareas_of(positions: &BTreeMap<u32, MapPosition>) -> BTreeMap<u32, u32> {
    positions.iter().filter(|(_, p)| p.subarea != 0).map(|(m, p)| (*m, p.subarea)).collect()
}

/// The maps standing on the grid cell `(x, y)`, in map order (what `LISTMAP` lists).
pub fn maps_at(positions: &BTreeMap<u32, MapPosition>, x: i32, y: i32) -> Vec<u32> {
    positions.iter().filter(|(_, p)| p.x == x && p.y == y).map(|(m, _)| *m).collect()
}

/// The collectors of the server and the maps that must wait.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Collectors {
    list: BTreeMap<u32, Collector>,
    /// map -> milliseconds since the epoch the wait counts from.
    waits: HashMap<u32, u64>,
    /// The numbers of the collectors a member has opened the exchange of (spec 53 §4); not stored.
    exchanging: HashSet<u32>,
    /// The log of what members withdrew, per collector number, for the notice of the close (spec 53 §4.2); not stored.
    log: HashMap<u32, Vec<(u32, u32)>>,
    /// The collectors in a fight (spec 53 §5), with the millisecond its placement began; not stored.
    fighting: HashMap<u32, u64>,
    /// The characters that offered to defend each collector in a fight (spec 53 §5.5), in the order they joined; not stored.
    defenders: HashMap<u32, Vec<i64>>,
}

impl Collectors {
    /// Whether a member has the exchange of the collector open.
    pub fn is_exchanging(&self, number: u32) -> bool {
        self.exchanging.contains(&number)
    }

    /// Marks the collector as in an exchange (or not).
    pub fn set_exchanging(&mut self, number: u32, on: bool) {
        if on {
            self.exchanging.insert(number);
        } else {
            self.exchanging.remove(&number);
        }
    }

    /// Whether the collector is in a fight.
    pub fn is_fighting(&self, number: u32) -> bool {
        self.fighting.contains_key(&number)
    }

    /// Marks the collector as in a fight whose placement began at `since` (ms), or out of it with `None`.
    pub fn set_fighting(&mut self, number: u32, since: Option<u64>) {
        match since {
            Some(ms) => {
                self.fighting.insert(number, ms);
            }
            None => {
                self.fighting.remove(&number);
                self.defenders.remove(&number);
            }
        }
    }

    /// A character offers to defend the collector `number` (`gTJ`, spec 53 §5.5). Refused (false) when the collector is
    /// not in a fight, the team is full (`max_team` defenders) or the character is already on the list.
    pub fn join_defence(&mut self, number: u32, who: i64, max_team: usize) -> bool {
        if !self.is_fighting(number) {
            return false;
        }
        let list = self.defenders.entry(number).or_default();
        if list.len() >= max_team || list.contains(&who) {
            return false;
        }
        list.push(who);
        true
    }

    /// A character withdraws from the defence of the collector `number` (`gTV`); whether it was on the list.
    pub fn leave_defence(&mut self, number: u32, who: i64) -> bool {
        let Some(list) = self.defenders.get_mut(&number) else { return false };
        let before = list.len();
        list.retain(|d| *d != who);
        list.len() != before
    }

    /// The characters that offered to defend the collector `number`, in the order they joined.
    pub fn defenders(&self, number: u32) -> &[i64] {
        self.defenders.get(&number).map_or(&[], Vec::as_slice)
    }

    /// Writes an entry of the log of the collector: one per model, the last value wins.
    pub fn note(&mut self, number: u32, model: u32, quantity: u32) {
        let log = self.log.entry(number).or_default();
        match log.iter_mut().find(|(m, _)| *m == model) {
            Some(entry) => entry.1 = quantity,
            None => log.push((model, quantity)),
        }
    }

    /// The log of the collector, as the notice writes it: `;<model>,<quantity>` per entry.
    pub fn log_text(&self, number: u32) -> String {
        self.log.get(&number).map_or_else(String::new, |l| l.iter().map(|(m, q)| format!(";{m},{q}")).collect())
    }

    /// The collector by its number.
    pub fn get(&self, number: u32) -> Option<&Collector> {
        self.list.get(&number)
    }

    pub fn get_mut(&mut self, number: u32) -> Option<&mut Collector> {
        self.list.get_mut(&number)
    }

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

    /// Whether `guild` already has a collector in the subarea of `map` (spec 53 §6.2): the game allows one collector of a
    /// guild per subarea. `subarea_of` gives the subarea of a map; a map it does not know has none and is never refused.
    pub fn subarea_taken(&self, guild: u32, map: u32, subarea_of: impl Fn(u32) -> Option<u32>) -> bool {
        let Some(subarea) = subarea_of(map) else { return false };
        self.of_guild(guild).any(|c| subarea_of(c.map) == Some(subarea))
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
        self.exchanging.remove(&number);
        self.log.remove(&number);
        self.fighting.remove(&number);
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
        Collectors {
            list,
            waits: HashMap::new(),
            exchanging: HashSet::new(),
            log: HashMap::new(),
            fighting: HashMap::new(),
            defenders: HashMap::new(),
        }
    }

    /// The text of `gITM` after the tag: one entry per collector of the guild, the first one marked with `+`; `null`
    /// when it has none. `coordinates` gives the map's (x, y); `nick` the guild's wait per level is in the next-harvest
    /// field.
    pub fn panel(&self, guild: &Guild, now_ms: u64, coordinates: impl Fn(u32) -> (i32, i32)) -> String {
        let entries: Vec<String> = self
            .of_guild(guild.id)
            .map(|c| {
                let (x, y) = coordinates(c.map);
                // in a fight: 1, the time left of the placement, its total and the places for defenders
                let state = match self.fighting.get(&c.number) {
                    Some(since) => format!("1;{};45000;7;", 45_000u64.saturating_sub(now_ms.saturating_sub(*since))),
                    None => "0;0;45000;7;".to_owned(),
                };
                format!(
                    "{};{},{},{},,-1,{};{},{},{};{state}",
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
        let panel = all.panel(&guild, 0, |_| (5, -3));
        assert_eq!(
            panel,
            "+-10000;e,q,Mestre,1000000,,-1,1600000;5pv,5,-3;0;0;45000;7;|-10001;e,q,Mestre,1000000,,-1,1600000;5pw,5,-3;0;0;45000;7;"
        );
        assert_eq!(Collectors::default().panel(&guild, 0, |_| (0, 0)), "null");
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
    fn a_guild_has_one_collector_per_subarea_and_a_map_without_subarea_data_is_never_refused() {
        let subareas: BTreeMap<u32, u32> = [(7411, 1), (7412, 1), (7413, 2)].into();
        let of = |m: u32| subareas.get(&m).copied();
        let mut all = Collectors::default();
        all.place(collector(1, 7411, 1));
        assert!(all.subarea_taken(1, 7412, of), "same guild, same subarea");
        assert!(!all.subarea_taken(1, 7413, of), "another subarea");
        assert!(!all.subarea_taken(2, 7412, of), "another guild");
        assert!(!all.subarea_taken(1, 9999, of), "a map with no subarea data");
        assert!(!all.subarea_taken(1, 7412, |_| None), "no subarea data at all");
    }

    #[test]
    fn the_positions_file_gives_coordinates_subareas_and_the_maps_of_a_cell() {
        let text = "# map:x:y:subarea\n7411:5:-3:12\n7412:5:-3:12\n7413:6:-3:13\n7414:0:0:0\n7411:9:9:9\n";
        let positions = parse_map_positions(text).unwrap();
        assert_eq!(positions[&7411], MapPosition { x: 5, y: -3, subarea: 12 }, "the first row of a map is kept");
        assert_eq!(maps_at(&positions, 5, -3), vec![7411, 7412]);
        let subareas = subareas_of(&positions);
        assert_eq!(subareas.get(&7413), Some(&13));
        assert!(!subareas.contains_key(&7414), "a subarea of 0 is none");
        // the limit of a collector per subarea refuses 7412 once the guild has one on 7411, and never refuses 7413
        let mut all = Collectors::default();
        all.place(collector(0, 7411, 1));
        let of = |m: u32| subareas.get(&m).copied();
        assert!(all.subarea_taken(1, 7412, of) && !all.subarea_taken(1, 7413, of));
        assert!(parse_map_positions("7411:5:-3\n").is_err() && parse_map_positions("a:1:2:3\n").is_err());
        assert_eq!(load_map_positions(None).unwrap(), BTreeMap::new());
    }

    #[test]
    fn defenders_join_a_collector_in_a_fight_up_to_the_team_and_leave_or_are_cleared_with_the_fight() {
        let mut all = Collectors::default();
        all.place(collector(0, 7411, 1));
        assert!(!all.join_defence(0, 5, 2), "a collector out of a fight has no defence");
        all.set_fighting(0, Some(10));
        assert!(all.join_defence(0, 5, 2));
        assert!(!all.join_defence(0, 5, 2), "once only");
        assert!(all.join_defence(0, 6, 2));
        assert!(!all.join_defence(0, 7, 2), "the team is full");
        assert_eq!(all.defenders(0), &[5, 6]);
        assert!(all.leave_defence(0, 5));
        assert!(!all.leave_defence(0, 5), "not on the list any more");
        assert_eq!(all.defenders(0), &[6]);
        all.set_fighting(0, None);
        assert!(all.defenders(0).is_empty(), "the fight is over");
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
