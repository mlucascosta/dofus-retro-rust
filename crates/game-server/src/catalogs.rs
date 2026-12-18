//! The twelve catalog files (spec 46 §30). Each file is optional: a missing file is an empty list. A bad line
//! refuses that file. This module only reads them; the game applies them where they act (spec 46 §32): the fights draw
//! their challenge from `desafios.txt`, the monster table takes the heroic groups, the extra monsters and the bandits
//! (`monsters::Table::with_catalog`), the maps take the fight schemas, a finished fight and a used object run their action
//! rows (`session::catalog_actions`). The market listings stay in the store, and `mercados.txt` is read by
//! [`crate::markets`], not here.

use retro_protocol::ids::CellId;
use retro_protocol::path::decode_cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const BANDITS: &str = "bandidos.txt";
pub const CHALLENGES: &str = "desafios.txt";
pub const END_FIGHTS: &str = "acoes-fim-luta.txt";
pub const EXTRAS: &str = "monstros-extras.txt";
pub const MORPHS: &str = "morfos.txt";
pub const HEROIC: &str = "grupos-heroicos.txt";
pub const HEROIC_FIXED: &str = "grupos-heroicos-fixos.txt";
pub const OBJECT_ACTIONS: &str = "acoes-objeto.txt";
pub const SCHEMAS: &str = "esquemas-luta.txt";
pub const TUTORIALS: &str = "tutorial.txt";
pub const MARKET_SEEDS: &str = "anuncios-mercado.txt";

/// One bandit row: monster ids, map ids, and the last pop time in milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bandit {
    pub mobs: Vec<i64>,
    pub maps: Vec<i64>,
    pub time: i64,
}

/// One fight-challenge row. The name is not stored. The fight still draws from its built-in table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChallengeRow {
    pub id: u32,
    pub xp: i64,
    pub drop: i64,
    pub per_monster: i64,
    pub conditions: i64,
}

/// One action run when a fight ends on a map. Several rows may share a map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndFight {
    pub map: u32,
    pub fight_type: i64,
    pub action: i64,
    pub args: String,
    pub cond: String,
}

/// One extra monster, named by area lists. A chance of `-1` is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraMonster {
    pub monster: u32,
    pub super_areas: Vec<i64>,
    pub sub_areas: Vec<i64>,
    pub chance: i64,
}

/// One full morph. `args` of `0` has no stat list; otherwise the numbers sit after `@`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Morph {
    pub id: u32,
    pub gfx: i64,
    pub spells: String,
    pub args: String,
}

impl Morph {
    /// The stat numbers, when the row has a list.
    pub fn stats(&self) -> Option<Vec<i64>> {
        if self.args == "0" || self.args.is_empty() {
            return None;
        }
        let rest = self.args.split_once('@').map(|(_, rest)| rest).unwrap_or(self.args.as_str());
        rest.split(',').map(|part| part.parse().ok()).collect()
    }
}

impl Morph {
    /// The spell list of the morph (`spell;level;place` entries separated by `,`) as the bar shows it. A place is one
    /// letter of the base 64 alphabet (`_` for no place, so the spell is left out) or, when it has more than one
    /// character or its letter is past 30, a decimal number; an entry that does not read is left out.
    pub fn spell_list(&self) -> Vec<crate::spells::Starting> {
        const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";
        let mut out = Vec::new();
        for entry in self.spells.split(',') {
            let f: Vec<&str> = entry.split(';').collect();
            let (Some(spell), Some(level), Some(place)) = (
                f.first().and_then(|x| x.parse::<u32>().ok()),
                f.get(1).and_then(|x| x.parse::<u8>().ok()),
                f.get(2).filter(|x| !x.is_empty()),
            ) else {
                continue;
            };
            let letter = place.chars().next().and_then(|c| ALPHABET.find(c));
            if letter == Some(63) {
                continue;
            }
            let place = if place.len() > 1 || letter.is_none_or(|p| p > 30) {
                place.parse::<u8>().ok()
            } else {
                letter.map(|p| p as u8)
            };
            if let Some(place) = place {
                out.push(crate::spells::Starting { spell, level, place });
            }
        }
        out
    }

    /// The stat sheet the morph imposes, when the row has a list of twelve numbers.
    pub fn imposed_stats(&self) -> Option<crate::characters::MorphStats> {
        let n = self.stats()?;
        let [life, ap, mp, vitality, wisdom, strength, intelligence, chance, agility, initiative, own, dungeon] = n[..]
        else {
            return None;
        };
        Some(crate::characters::MorphStats {
            life,
            ap,
            mp,
            vitality,
            wisdom,
            strength,
            intelligence,
            chance,
            agility,
            initiative,
            own_stats: own == 1,
            dungeon: dungeon == 1,
        })
    }
}

/// One heroic group. `group` is `monster,level,level` parts separated by `;`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeroicGroup {
    pub id: i64,
    pub map: u32,
    pub cell: i32,
    pub group: String,
    pub objects: Vec<i64>,
    pub stars: i64,
}

/// One fixed heroic group. That table has no stars column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeroicFixed {
    pub map: u32,
    pub cell: i32,
    pub group: String,
    pub objects: Vec<i64>,
}

/// One object action. Several rows of one template are kept, in file order. `args` may contain `:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectAction {
    pub template: u32,
    pub kind: String,
    pub args: String,
}

/// One fight-place schema. Teams are split by `|`; each cell is two path symbols.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema {
    pub id: u32,
    pub places: String,
    pub teams: Vec<Vec<CellId>>,
}

/// One tutorial row. The six step fields stay as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tutorial {
    pub id: u32,
    pub start: String,
    pub rewards: [String; 4],
    pub end: String,
}

/// One saved market listing. The live listings stay in the store; this is only the seed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketSeed {
    pub id: u32,
    pub map: u32,
    pub owner: i64,
    pub price: i64,
    pub count: i64,
    pub item: u32,
    pub date: String,
}

/// Every catalog file of the data folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    pub bandits: Vec<Bandit>,
    pub challenges: Vec<ChallengeRow>,
    pub end_fights: Vec<EndFight>,
    pub extras: Vec<ExtraMonster>,
    pub morphs: Vec<Morph>,
    pub heroic: Vec<HeroicGroup>,
    pub heroic_fixed: Vec<HeroicFixed>,
    pub object_actions: BTreeMap<u32, Vec<ObjectAction>>,
    pub schemas: BTreeMap<u32, Schema>,
    pub tutorials: BTreeMap<u32, Tutorial>,
    pub market_seeds: Vec<MarketSeed>,
}

impl Catalog {
    /// Reads the folder. Without a folder, or without a file, that part is empty.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        Ok(Catalog {
            bandits: read(dir, BANDITS, parse_bandits)?,
            challenges: read(dir, CHALLENGES, parse_challenges)?,
            end_fights: read(dir, END_FIGHTS, parse_end_fights)?,
            extras: read(dir, EXTRAS, parse_extras)?,
            morphs: read(dir, MORPHS, parse_morphs)?,
            heroic: read(dir, HEROIC, parse_heroic)?,
            heroic_fixed: read(dir, HEROIC_FIXED, parse_heroic_fixed)?,
            object_actions: read(dir, OBJECT_ACTIONS, parse_object_actions)?,
            schemas: read(dir, SCHEMAS, parse_schemas)?,
            tutorials: read(dir, TUTORIALS, parse_tutorials)?,
            market_seeds: read(dir, MARKET_SEEDS, parse_market_seeds)?,
        })
    }

    /// The table the fights draw their challenge from, as the rows the fight reads (`desafios.txt`).
    pub fn challenge_table(&self) -> Vec<crate::fight::ChallengeRow> {
        let narrow = |n: i64| u32::try_from(n).unwrap_or(0);
        self.challenges
            .iter()
            .map(|c| (c.id, narrow(c.xp), narrow(c.drop), narrow(c.per_monster), narrow(c.conditions)))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.bandits.is_empty()
            && self.challenges.is_empty()
            && self.end_fights.is_empty()
            && self.extras.is_empty()
            && self.morphs.is_empty()
            && self.heroic.is_empty()
            && self.heroic_fixed.is_empty()
            && self.object_actions.is_empty()
            && self.schemas.is_empty()
            && self.tutorials.is_empty()
            && self.market_seeds.is_empty()
    }
}

fn read<T: Default>(dir: &Path, file: &str, parse: fn(&str) -> Result<T, String>) -> Result<T, String> {
    let path = dir.join(file);
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text).map_err(|e| format!("{file}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn rows(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().filter_map(|(n, line)| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            None
        } else {
            Some((n + 1, line))
        }
    })
}

fn bad(line: usize, what: &str) -> String {
    format!("line {line}: {what}")
}

fn fields(line: &str, n: usize) -> Option<Vec<&str>> {
    let found: Vec<&str> = line.split(':').collect();
    (found.len() == n).then_some(found)
}

fn whole(text: &str) -> Option<i64> {
    text.parse().ok()
}

fn positive(text: &str) -> Option<u32> {
    text.parse::<u32>().ok().filter(|n| *n > 0)
}

fn map_id(text: &str) -> Option<u32> {
    text.parse().ok()
}

fn id_list(text: &str) -> Option<Vec<i64>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    text.split(',').map(|part| part.parse().ok()).collect()
}

fn heroic_group(raw: &str) -> bool {
    raw.is_empty()
        || raw.split(';').all(|member| {
            let parts: Vec<&str> = member.split(',').collect();
            parts.len() == 3 && parts.iter().all(|part| part.parse::<i64>().is_ok())
        })
}

/// `mobs:maps:time`.
pub fn parse_bandits(text: &str) -> Result<Vec<Bandit>, String> {
    let mut rows_out = Vec::new();
    for (n, line) in rows(text) {
        let Some(f) = fields(line, 3) else { return Err(bad(n, "three fields expected")) };
        let (Some(mobs), Some(maps), Some(time)) = (id_list(f[0]), id_list(f[1]), whole(f[2])) else {
            return Err(bad(n, "a field does not read"));
        };
        rows_out.push(Bandit { mobs, maps, time });
    }
    Ok(rows_out)
}

/// `id:xp:drop:per_monster:conditions`. A repeated id refuses the file.
pub fn parse_challenges(text: &str) -> Result<Vec<ChallengeRow>, String> {
    let mut rows_out = Vec::new();
    let mut seen = BTreeSet::new();
    for (n, line) in rows(text) {
        let Some(f) = fields(line, 5) else { return Err(bad(n, "five fields expected")) };
        let Some(id) = positive(f[0]) else { return Err(bad(n, "id is out of range")) };
        let nums: Option<Vec<i64>> = f[1..].iter().map(|s| whole(s)).collect();
        let Some(nums) = nums else { return Err(bad(n, "a field does not read")) };
        if !seen.insert(id) {
            return Err(bad(n, "this id is already in the file"));
        }
        rows_out.push(ChallengeRow { id, xp: nums[0], drop: nums[1], per_monster: nums[2], conditions: nums[3] });
    }
    Ok(rows_out)
}

/// `map:fight_type:action:args:condition`. Every row is kept.
pub fn parse_end_fights(text: &str) -> Result<Vec<EndFight>, String> {
    let mut rows_out = Vec::new();
    for (n, line) in rows(text) {
        let Some(f) = fields(line, 5) else { return Err(bad(n, "five fields expected")) };
        let (Some(map), Some(fight_type), Some(action)) = (map_id(f[0]), whole(f[1]), whole(f[2])) else {
            return Err(bad(n, "a field does not read"));
        };
        rows_out.push(EndFight { map, fight_type, action, args: f[3].to_string(), cond: f[4].to_string() });
    }
    Ok(rows_out)
}

/// `monster:super_areas:sub_areas:chance`.
pub fn parse_extras(text: &str) -> Result<Vec<ExtraMonster>, String> {
    let mut rows_out = Vec::new();
    for (n, line) in rows(text) {
        let Some(f) = fields(line, 4) else { return Err(bad(n, "four fields expected")) };
        let (Some(monster), Some(super_areas), Some(sub_areas), Some(chance)) =
            (positive(f[0]), id_list(f[1]), id_list(f[2]), whole(f[3]))
        else {
            return Err(bad(n, "a field does not read"));
        };
        rows_out.push(ExtraMonster { monster, super_areas, sub_areas, chance });
    }
    Ok(rows_out)
}

/// `id:gfx:spells:args`.
pub fn parse_morphs(text: &str) -> Result<Vec<Morph>, String> {
    let mut rows_out = Vec::new();
    let mut seen = BTreeSet::new();
    for (n, line) in rows(text) {
        let Some(f) = fields(line, 4) else { return Err(bad(n, "four fields expected")) };
        let (Some(id), Some(gfx)) = (positive(f[0]), whole(f[1])) else {
            return Err(bad(n, "a field does not read"));
        };
        if !seen.insert(id) {
            return Err(bad(n, "this id is already in the file"));
        }
        rows_out.push(Morph { id, gfx, spells: f[2].to_string(), args: f[3].to_string() });
    }
    Ok(rows_out)
}

/// `id:map:cell:group:objects:stars`.
pub fn parse_heroic(text: &str) -> Result<Vec<HeroicGroup>, String> {
    let mut rows_out = Vec::new();
    for (n, line) in rows(text) {
        let Some(f) = fields(line, 6) else { return Err(bad(n, "six fields expected")) };
        let (Some(id), Some(map), Some(cell), Some(objects), Some(stars)) =
            (whole(f[0]), map_id(f[1]), whole(f[2]), id_list(f[4]), whole(f[5]))
        else {
            return Err(bad(n, "a field does not read"));
        };
        if cell < 0 || !heroic_group(f[3]) {
            return Err(bad(n, "the group does not read"));
        }
        rows_out.push(HeroicGroup { id, map, cell: cell as i32, group: f[3].to_string(), objects, stars });
    }
    Ok(rows_out)
}

/// `map:cell:group:objects`.
pub fn parse_heroic_fixed(text: &str) -> Result<Vec<HeroicFixed>, String> {
    let mut rows_out = Vec::new();
    for (n, line) in rows(text) {
        let Some(f) = fields(line, 4) else { return Err(bad(n, "four fields expected")) };
        let (Some(map), Some(cell), Some(objects)) = (map_id(f[0]), whole(f[1]), id_list(f[3])) else {
            return Err(bad(n, "a field does not read"));
        };
        if cell < 0 || !heroic_group(f[2]) {
            return Err(bad(n, "the group does not read"));
        }
        rows_out.push(HeroicFixed { map, cell: cell as i32, group: f[2].to_string(), objects });
    }
    Ok(rows_out)
}

/// `template:type:args`. `args` is the rest of the line, so it may contain `:`.
pub fn parse_object_actions(text: &str) -> Result<BTreeMap<u32, Vec<ObjectAction>>, String> {
    let mut rows_out: BTreeMap<u32, Vec<ObjectAction>> = BTreeMap::new();
    for (n, line) in rows(text) {
        let mut parts = line.splitn(3, ':');
        let (Some(template), Some(kind), Some(args)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(bad(n, "three fields expected"));
        };
        let Some(template) = positive(template) else { return Err(bad(n, "template is out of range")) };
        // `-1` is the empty effect of the reference: the row exists and no step comes from it.
        if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_digit() || matches!(c, ';' | '-')) {
            return Err(bad(n, "type does not read"));
        }
        rows_out.entry(template).or_default().push(ObjectAction {
            template,
            kind: kind.to_string(),
            args: args.to_string(),
        });
    }
    Ok(rows_out)
}

/// `id:places`.
pub fn parse_schemas(text: &str) -> Result<BTreeMap<u32, Schema>, String> {
    let mut rows_out = BTreeMap::new();
    for (n, line) in rows(text) {
        let Some((id, places)) = line.split_once(':') else { return Err(bad(n, "two fields expected")) };
        let Some(id) = positive(id) else { return Err(bad(n, "id is out of range")) };
        let Some(teams) = schema_teams(places) else { return Err(bad(n, "a place code does not read")) };
        if rows_out.contains_key(&id) {
            return Err(bad(n, "this id is already in the file"));
        }
        rows_out.insert(id, Schema { id, places: places.to_string(), teams });
    }
    Ok(rows_out)
}

fn schema_teams(places: &str) -> Option<Vec<Vec<CellId>>> {
    let mut teams = Vec::new();
    for team in places.split('|') {
        if team.is_empty() {
            teams.push(Vec::new());
            continue;
        }
        let chars: Vec<char> = team.chars().collect();
        if chars.len() % 2 != 0 {
            return None;
        }
        let mut cells = Vec::new();
        for pair in chars.chunks(2) {
            let code: String = pair.iter().collect();
            cells.push(decode_cell(&code).ok()?);
        }
        teams.push(cells);
    }
    Some(teams)
}

/// `id:start:reward1:reward2:reward3:reward4:end`.
pub fn parse_tutorials(text: &str) -> Result<BTreeMap<u32, Tutorial>, String> {
    let mut rows_out = BTreeMap::new();
    for (n, line) in rows(text) {
        let Some(f) = fields(line, 7) else { return Err(bad(n, "seven fields expected")) };
        let Some(id) = positive(f[0]) else { return Err(bad(n, "id is out of range")) };
        if rows_out.contains_key(&id) {
            return Err(bad(n, "this id is already in the file"));
        }
        rows_out.insert(
            id,
            Tutorial {
                id,
                start: f[1].to_string(),
                rewards: [f[2].to_string(), f[3].to_string(), f[4].to_string(), f[5].to_string()],
                end: f[6].to_string(),
            },
        );
    }
    Ok(rows_out)
}

/// `id:map:owner:price:count:item:date`. The date is the last field and may contain `:`.
pub fn parse_market_seeds(text: &str) -> Result<Vec<MarketSeed>, String> {
    let mut rows_out = Vec::new();
    let mut seen = BTreeSet::new();
    for (n, line) in rows(text) {
        let parts: Vec<&str> = line.splitn(7, ':').collect();
        if parts.len() != 7 {
            return Err(bad(n, "seven fields expected"));
        }
        let (Some(id), Some(map), Some(owner), Some(price), Some(count), Some(item)) = (
            positive(parts[0]),
            map_id(parts[1]),
            whole(parts[2]),
            whole(parts[3]),
            whole(parts[4]),
            positive(parts[5]),
        ) else {
            return Err(bad(n, "a field does not read"));
        };
        if price < 0 || count <= 0 {
            return Err(bad(n, "price or count is out of range"));
        }
        if !seen.insert(id) {
            return Err(bad(n, "this id is already in the file"));
        }
        rows_out.push(MarketSeed { id, map, owner, price, count, item, date: parts[6].to_string() });
    }
    Ok(rows_out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_spell_list_of_a_morph_reads_letters_digits_and_leaves_out_the_placeless() {
        let m = Morph { id: 1, gfx: 1, spells: "10;1;b,11;2;_,12;3;126,13;1;F,x;1;a,14;1;".into(), args: "0".into() };
        let got: Vec<(u32, u8, u8)> = m.spell_list().iter().map(|s| (s.spell, s.level, s.place)).collect();
        assert_eq!(got, vec![(10, 1, 1), (12, 3, 126)], "no place, a letter past 30 and a bad id are left out");
    }

    #[test]
    fn the_stat_list_of_a_morph_needs_twelve_numbers() {
        let m = Morph { id: 1, gfx: 1, spells: String::new(), args: "1@10,9,5,20,0,30,40,50,60,7,1,0".into() };
        let s = m.imposed_stats().expect("twelve numbers");
        assert_eq!((s.life, s.ap, s.mp, s.vitality, s.strength, s.agility, s.initiative), (10, 9, 5, 20, 30, 60, 7));
        assert!(s.own_stats && !s.dungeon);
        assert_eq!(Morph { args: "1@1,2,3".into(), ..m.clone() }.imposed_stats(), None);
        assert_eq!(Morph { args: "0".into(), ..m }.imposed_stats(), None);
    }

    use super::*;

    #[test]
    fn bandits_keep_the_lists_and_a_bad_line_is_refused() {
        let rows = parse_bandits("465,466:7411,7412:0\n").expect("parses");
        assert_eq!(rows, vec![Bandit { mobs: vec![465, 466], maps: vec![7411, 7412], time: 0 }]);
        assert!(parse_bandits("nope:1:1\n").is_err());
    }

    #[test]
    fn challenges_keep_the_numbers_and_refuse_a_repeated_id() {
        let rows = parse_challenges("1:40:40:2:0\n").expect("parses");
        assert_eq!(rows[0], ChallengeRow { id: 1, xp: 40, drop: 40, per_monster: 2, conditions: 0 });
        assert!(parse_challenges("1:1:1:1:1\n1:2:2:2:2\n").is_err());
    }

    #[test]
    fn end_fights_keep_every_row_of_a_map() {
        let rows = parse_end_fights("325:4:0:12,40:\n325:4:1:9:\n").expect("parses");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].map, 325);
        assert_eq!(rows[0].args, "12,40");
        assert!(rows[0].cond.is_empty());
        assert!(parse_end_fights("325:4:0\n").is_err());
    }

    #[test]
    fn extra_monsters_keep_an_empty_area_and_a_negative_chance() {
        let rows = parse_extras("253::4,5:-1\n").expect("parses");
        assert_eq!(rows[0].monster, 253);
        assert!(rows[0].super_areas.is_empty());
        assert_eq!(rows[0].sub_areas, vec![4, 5]);
        assert_eq!(rows[0].chance, -1);
        assert!(parse_extras("0:1:2:3\n").is_err());
    }

    #[test]
    fn morphs_read_a_stat_list_and_a_row_without_one() {
        let rows = parse_morphs("1:1700:35;1;a:x@10,6,3\n2:-1::0\n").expect("parses");
        assert_eq!(rows[0].stats(), Some(vec![10, 6, 3]));
        assert_eq!(rows[1].gfx, -1);
        assert_eq!(rows[1].stats(), None);
        assert!(parse_morphs("1:1::0\n1:2::0\n").is_err());
    }

    #[test]
    fn heroic_groups_keep_the_members_and_the_stars() {
        let rows = parse_heroic("9:7411:120:465,10,10;466,8,8:100,101:20\n").expect("parses");
        assert_eq!(rows[0].id, 9);
        assert_eq!(rows[0].group, "465,10,10;466,8,8");
        assert_eq!(rows[0].objects, vec![100, 101]);
        assert_eq!(rows[0].stars, 20);
        assert!(parse_heroic("9:7411:120:bad::0\n").is_err());
    }

    #[test]
    fn fixed_heroic_groups_have_no_stars() {
        let rows = parse_heroic_fixed("7411:80:465,10,10:50\n").expect("parses");
        assert_eq!(rows[0].map, 7411);
        assert_eq!(rows[0].cell, 80);
        assert_eq!(rows[0].objects, vec![50]);
        assert!(parse_heroic_fixed("1:2:1,2:\n").is_err());
    }

    #[test]
    fn object_actions_keep_every_row_and_arguments_with_a_colon() {
        let rows = parse_object_actions("281:0:900,300\n281:1:a:b\n").expect("parses");
        let actions = rows.get(&281).expect("template 281");
        assert_eq!(actions.len(), 2);
        assert_eq!(actions[1].args, "a:b");
        assert!(parse_object_actions("281:go:1\n").is_err());
    }

    #[test]
    fn the_empty_effect_type_of_the_reference_reads() {
        let rows = parse_object_actions("7124:-1:Empty effect\n").expect("parses");
        assert_eq!(rows.get(&7124).expect("template 7124")[0].kind, "-1");
    }

    #[test]
    fn schemas_decode_each_team() {
        let rows = parse_schemas("# note\n11:ab|cd\n").expect("parses");
        let schema = rows.get(&11).expect("schema 11");
        assert_eq!(schema.teams, vec![vec![CellId(1)], vec![CellId(2 * 64 + 3)]]);
        assert!(parse_schemas("12:abc\n").is_err());
    }

    #[test]
    fn tutorials_keep_the_six_step_fields() {
        let rows = parse_tutorials("21:1@2:::::3@4\n").expect("parses");
        let row = rows.get(&21).expect("tutorial 21");
        assert_eq!(row.start, "1@2");
        assert_eq!(row.end, "3@4");
        assert!(row.rewards.iter().all(|reward| reward.is_empty()));
        assert!(parse_tutorials("21:1\n").is_err());
    }

    #[test]
    fn market_seeds_keep_a_date_with_a_colon() {
        let rows = parse_market_seeds("4:4216:7:100:10:281:12:00\n").expect("parses");
        assert_eq!(rows[0].item, 281);
        assert_eq!(rows[0].date, "12:00");
        assert!(parse_market_seeds("4:1:1:1:1:1:0\n4:1:1:1:1:1:0\n").is_err());
    }

    #[test]
    fn a_missing_folder_loads_an_empty_catalog() {
        assert!(Catalog::load(None).unwrap().is_empty());
        let dir = std::env::temp_dir().join(format!("catalogs-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("creates the folder");
        assert!(Catalog::load(Some(&dir)).unwrap().is_empty());
        std::fs::write(dir.join(EXTRAS), "253::4,5:-1\n").expect("writes");
        let loaded = Catalog::load(Some(&dir)).unwrap();
        assert_eq!(loaded.extras.len(), 1);
        assert!(loaded.bandits.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
