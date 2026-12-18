//! Jobs and gathering: the rules of harvesting a resource object, rolled as the game does (spec 45). These are
//! pure functions: the caller gives the level, the minimum level of the skill and a seed for each draw. The tables
//! they need (skill per object, tool per job, animation times, experience per job level) are read by [`GatherTable`]
//! from the text files of spec 46 §8. The session does not call them yet: the object state per cell and the timers
//! are missing (spec 45 §10).
use std::collections::HashMap;
use std::path::Path;

/// Gathering time when the character is at the minimum of the skill: 12 seconds, less 100 milliseconds for each level above it.
pub const GATHER_BASE_MS: u64 = 12_000;
/// What each level above the minimum takes off the gathering time.
pub const GATHER_STEP_MS: u64 = 100;
/// Shortest respawn of a gathered resource, counted from the reward.
pub const RESPAWN_MIN_MS: u64 = 6_000;
/// Longest respawn of a gathered resource, counted from the reward.
pub const RESPAWN_MAX_MS: u64 = 10_000;
/// Fishing time when the character is at the minimum of the skill: 16 seconds (gathering takes 12).
pub const FISH_BASE_MS: u64 = 16_000;

/// What a skill does when it is used: a common gathering, a fishing skill that can fail, or a fishing skill that always works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillKind {
    Gather,
    Fish,
    FishSure,
}

/// Whether a character can use a skill that needs `min_level`. A job the character does not know (level 0) is refused,
/// even when the skill needs nothing: the game refuses it before it checks the level.
pub fn meets_level(job_level: u32, min_level: u32) -> bool {
    job_level > 0 && job_level >= min_level
}

/// Milliseconds a gathering takes, or None when the level is not enough. The difference is `job_level - min_level`, and
/// the game does not clamp it: the subtraction saturates here only so a level above 100 cannot wrap around.
pub fn gather_time_ms(job_level: u32, min_level: u32) -> Option<u64> {
    if !meets_level(job_level, min_level) {
        return None;
    }
    let diff = u64::from(job_level - min_level);
    Some(GATHER_BASE_MS.saturating_sub(GATHER_STEP_MS * diff))
}

/// How many units a gathering gives: a whole number from 1 to `2 + difference / 5` (the division rounds down), both ends
/// included, drawn with `seed`. None when the level is not enough.
pub fn gather_quantity(job_level: u32, min_level: u32, seed: u64) -> Option<i64> {
    if !meets_level(job_level, min_level) {
        return None;
    }
    let diff = i64::from(job_level - min_level);
    Some(between(1, 2 + diff / 5, seed))
}

/// Milliseconds until a gathered resource is back: a whole number from [`RESPAWN_MIN_MS`] to [`RESPAWN_MAX_MS`], both
/// ends included, drawn with `seed`.
pub fn respawn_ms(seed: u64) -> u64 {
    respawn_in(RESPAWN_MIN_MS, RESPAWN_MAX_MS, seed)
}

/// Milliseconds until a resource is back when its skill gives its own range: a whole number from `min` to `max`, both
/// ends included, drawn with `seed` (the table gives the range of each skill, spec 45 §9).
pub fn respawn_in(min: u64, max: u64, seed: u64) -> u64 {
    between(min as i64, max as i64, seed) as u64
}

/// The chance, in percent, that a fishing attempt works. Gathering has no such roll, so it has no chance (`None`).
/// `hour` is the hour of the day on the server clock, from 0 to 23. The game checks the level first, then the hour.
pub fn fish_chance(kind: SkillKind, job_level: u32, hour: u32) -> Option<f64> {
    match kind {
        SkillKind::Gather => None,
        SkillKind::FishSure => Some(100.0),
        SkillKind::Fish if job_level < 30 => Some(40.0),
        SkillKind::Fish if fish_sure_hour(hour) => Some(100.0),
        SkillKind::Fish => Some(66.6),
    }
}

/// The hours in which fishing always works: 23h to 2h59, 6h to 8h59 and 18h to 20h59.
fn fish_sure_hour(hour: u32) -> bool {
    !(3..23).contains(&hour) || (6..9).contains(&hour) || (18..21).contains(&hour)
}

/// Whether a roll with `seed` works for a chance in percent. The roll is a number from 0 up to 100, not included, and
/// it works when it is not above the chance: a chance of 100 always works.
pub fn fish_succeeds(chance: f64, seed: u64) -> bool {
    let fraction = (mix(seed) >> 11) as f64 / (1u64 << 53) as f64;
    fraction * 100.0 <= chance
}

/// Milliseconds a fishing takes, or None when the level is not enough. It is the fishing base less 100 ms for each
/// level above the minimum, and it is cut in half when the attempt works. The base is even, so the half is whole.
pub fn fish_time_ms(job_level: u32, min_level: u32, success: bool) -> Option<u64> {
    if !meets_level(job_level, min_level) {
        return None;
    }
    let diff = u64::from(job_level - min_level);
    let full = FISH_BASE_MS.saturating_sub(GATHER_STEP_MS * diff);
    Some(if success { full / 2 } else { full })
}

/// One item of a fishing list, drawn with `seed`: every item has the same chance. None for an empty list.
pub fn fish_item(items: &[u32], seed: u64) -> Option<u32> {
    if items.is_empty() {
        return None;
    }
    let index = between(0, items.len() as i64 - 1, seed) as usize;
    Some(items[index])
}

/// What a fishing attempt decides when it starts: whether it works (a roll with `seed`) and how long it takes.
/// None for a gathering skill, or when the level is not enough.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FishStart {
    pub success: bool,
    pub duration_ms: u64,
}

pub fn fish_start(kind: SkillKind, job_level: u32, min_level: u32, hour: u32, seed: u64) -> Option<FishStart> {
    let chance = fish_chance(kind, job_level, hour)?;
    let success = fish_succeeds(chance, seed);
    Some(FishStart { success, duration_ms: fish_time_ms(job_level, min_level, success)? })
}

/// What a successful attempt gives when it ends: one item of the list, a quantity, and the experience of the skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FishCatch {
    pub item: u32,
    pub quantity: i64,
    pub xp: u64,
}

/// The reward of a fishing attempt. The item is drawn with `seed_item` and the quantity with `seed_quantity`, and the
/// quantity uses the level at the end of the action. None when the attempt failed, or the skill has no item.
pub fn fish_catch(
    skill: &GatherSkill,
    job_level_at_end: u32,
    success: bool,
    seed_item: u64,
    seed_quantity: u64,
) -> Option<FishCatch> {
    if !success {
        return None;
    }
    let item = fish_item(&skill.items, seed_item)?;
    let quantity = gather_quantity(job_level_at_end, skill.min_level, seed_quantity)?;
    Some(FishCatch { item, quantity, xp: skill.xp })
}

/// The tool a gathering needs: a kind of tool (the tool type of the job), or one of a list of item ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolRule {
    Kind(u32),
    Ids(Vec<u32>),
}

/// Whether the weapon in hand is the tool a job needs. No weapon (`None` for both) never matches.
pub fn tool_matches(rule: &ToolRule, tool_kind: Option<u32>, tool_id: Option<u32>) -> bool {
    match rule {
        ToolRule::Kind(kind) => tool_kind == Some(*kind),
        ToolRule::Ids(ids) => tool_id.is_some_and(|id| ids.contains(&id)),
    }
}

/// A value from `low` to `high` taken from `seed`; `low` when `high` is not above it. Same finaliser as the spell
/// draws, kept here so the jobs do not depend on the spell module.
fn between(low: i64, high: i64, seed: u64) -> i64 {
    if high <= low {
        return low;
    }
    let span = (high - low + 1) as u64;
    low + (mix(seed) % span) as i64
}

/// The 64-bit finaliser the draws use: the same seed always gives the same value.
fn mix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// One gathering skill of one resource object: what a character gets from it (`coleta-pericias.txt`). The last three
/// fields are the fishing ones; a gathering row has `kind` gather, the item as its only item, and no rods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatherSkill {
    pub job: u32,
    pub min_level: u32,
    pub item: u32,
    pub xp: u64,
    pub respawn_min: u64,
    pub respawn_max: u64,
    pub kind: SkillKind,
    /// The items a fishing draws from. A gathering row has just `item`.
    pub items: Vec<u32>,
    /// The rods a fishing skill accepts. Empty for gathering, which checks the tool of its job.
    pub rods: Vec<u32>,
}

impl GatherSkill {
    /// The tool the skill checks: its own rods when it has a list, otherwise the tool of its job. `None` means no check.
    pub fn tool_rule(&self, job_tool: Option<&JobTool>) -> Option<ToolRule> {
        if self.rods.is_empty() {
            job_tool.and_then(JobTool::rule)
        } else {
            Some(ToolRule::Ids(self.rods.clone()))
        }
    }
}

/// How a job checks its tool when gathering (`ferramentas-oficios.txt`): a tool type, or no check at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobTool {
    Kind(u32),
    NoCheck,
}

impl JobTool {
    /// The rule the gathering checks, or `None` when it checks nothing.
    pub fn rule(&self) -> Option<ToolRule> {
        match self {
            JobTool::Kind(kind) => Some(ToolRule::Kind(*kind)),
            JobTool::NoCheck => None,
        }
    }
}

/// How long the animation of a resource graphic takes, in milliseconds (`animacoes-coleta.txt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animation {
    pub object: u32,
    pub in_use_ms: u64,
    pub readying_ms: u64,
}

/// The gathering tables of spec 46 §8, read from text. Every lookup is by the key the file uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GatherTable {
    skills: HashMap<(u32, u32), GatherSkill>,
    tools: HashMap<u32, JobTool>,
    animations: HashMap<u32, Animation>,
    job_xp: Vec<u64>,
}

impl GatherTable {
    /// How many gathering skills the table has.
    pub fn len(&self) -> usize {
        self.skills.len()
    }

    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// Reads the four files of `dir`. Without a directory the table is empty, as for the other data.
    pub fn load(dir: Option<&Path>) -> Result<GatherTable, String> {
        let Some(dir) = dir else {
            return Ok(GatherTable::default());
        };
        let read = |name: &str| -> Result<String, String> {
            let path = dir.join(name);
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
        };
        GatherTable::parse(
            &read("coleta-pericias.txt")?,
            &read("ferramentas-oficios.txt")?,
            &read("animacoes-coleta.txt")?,
            &read("experiencia-oficios.txt")?,
        )
    }

    /// Reads the four texts, in the order of [`GatherTable::load`]. A bad line is refused with its file and number.
    pub fn parse(skills: &str, tools: &str, animations: &str, job_xp: &str) -> Result<GatherTable, String> {
        let mut table = GatherTable::default();
        for (number, line) in content_lines(skills) {
            let parts = skill_fields(line, number)?;
            let [skill, job, object, min_level, item, xp, respawn_min, respawn_max]: [&str; 8] =
                parts[..8].try_into().map_err(|_| format!("coleta-pericias.txt:{number}: campos a menos"))?;
            let key =
                (num(skill, "coleta-pericias.txt", number)? as u32, num(object, "coleta-pericias.txt", number)? as u32);
            let kind = match parts.get(8).copied() {
                None => SkillKind::Gather,
                Some("fish") => SkillKind::Fish,
                Some("fish-sure") => SkillKind::FishSure,
                Some(other) => {
                    return Err(format!(
                        "coleta-pericias.txt:{number}: tipo '{other}' desconhecido (fish ou fish-sure)"
                    ))
                }
            };
            let item = num(item, "coleta-pericias.txt", number)? as u32;
            // An empty list field counts as absent, so a fishing row can give the rods and leave the items to its item.
            let items = match parts.get(9).copied() {
                None | Some("") => vec![item],
                Some(list) => id_list(list, "coleta-pericias.txt", number)?,
            };
            let rods = match parts.get(10).copied() {
                None | Some("") => Vec::new(),
                Some(list) => id_list(list, "coleta-pericias.txt", number)?,
            };
            if kind != SkillKind::Gather && rods.is_empty() {
                return Err(format!("coleta-pericias.txt:{number}: perícia de pesca sem vara"));
            }
            let gather = GatherSkill {
                job: num(job, "coleta-pericias.txt", number)? as u32,
                min_level: num(min_level, "coleta-pericias.txt", number)? as u32,
                item,
                xp: num(xp, "coleta-pericias.txt", number)?,
                respawn_min: num(respawn_min, "coleta-pericias.txt", number)?,
                respawn_max: num(respawn_max, "coleta-pericias.txt", number)?,
                kind,
                items,
                rods,
            };
            if gather.respawn_max < gather.respawn_min {
                return Err(format!("coleta-pericias.txt:{number}: reaparecimento máximo menor que o mínimo"));
            }
            if table.skills.insert(key, gather).is_some() {
                return Err(format!("coleta-pericias.txt:{number}: perícia e objeto repetidos"));
            }
        }
        for (number, line) in content_lines(tools) {
            let (job, rule) =
                line.split_once(':').ok_or_else(|| format!("ferramentas-oficios.txt:{number}: linha sem ':'"))?;
            let job = num(job, "ferramentas-oficios.txt", number)? as u32;
            let rule = match rule.split_once(':') {
                Some(("type", kind)) => JobTool::Kind(num(kind, "ferramentas-oficios.txt", number)? as u32),
                None if rule == "none" => JobTool::NoCheck,
                _ => return Err(format!("ferramentas-oficios.txt:{number}: esperado type:N ou none")),
            };
            if table.tools.insert(job, rule).is_some() {
                return Err(format!("ferramentas-oficios.txt:{number}: ofício repetido"));
            }
        }
        for (number, line) in content_lines(animations) {
            let [graphic, object, in_use_ms, readying_ms] = fields::<4>(line, "animacoes-coleta.txt", number)?;
            let anim = Animation {
                object: num(object, "animacoes-coleta.txt", number)? as u32,
                in_use_ms: num(in_use_ms, "animacoes-coleta.txt", number)?,
                readying_ms: num(readying_ms, "animacoes-coleta.txt", number)?,
            };
            if table.animations.insert(num(graphic, "animacoes-coleta.txt", number)? as u32, anim).is_some() {
                return Err(format!("animacoes-coleta.txt:{number}: gráfico repetido"));
            }
        }
        for (expected, (number, line)) in (1u64..).zip(content_lines(job_xp)) {
            let [level, xp] = fields::<2>(line, "experiencia-oficios.txt", number)?;
            if num(level, "experiencia-oficios.txt", number)? != expected {
                return Err(format!("experiencia-oficios.txt:{number}: níveis devem vir em ordem, a partir de 1"));
            }
            let xp = num(xp, "experiencia-oficios.txt", number)?;
            if table.job_xp.last().is_some_and(|prev| xp < *prev) {
                return Err(format!("experiencia-oficios.txt:{number}: experiência não pode cair"));
            }
            table.job_xp.push(xp);
        }
        Ok(table)
    }

    /// The skill of `object` for the gathering skill `skill`, when the object takes it.
    pub fn skill(&self, skill: u32, object: u32) -> Option<&GatherSkill> {
        self.skills.get(&(skill, object))
    }

    /// The tool check of `job`, or `None` when the table does not list the job.
    pub fn job_tool(&self, job: u32) -> Option<&JobTool> {
        self.tools.get(&job)
    }

    /// The animation times of a graphic.
    pub fn animation(&self, graphic: u32) -> Option<Animation> {
        self.animations.get(&graphic).copied()
    }

    /// Total experience a job needs to reach `level` (level 1 is the first). `None` outside the table.
    pub fn job_xp(&self, level: u32) -> Option<u64> {
        let index = usize::try_from(level).ok()?.checked_sub(1)?;
        self.job_xp.get(index).copied()
    }
}

/// The lines of a text with their numbers, skipping blank lines.
fn content_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().map(|(i, l)| (i + 1, l.trim_end())).filter(|(_, l)| !l.is_empty())
}

/// Exactly `N` fields separated by `:`, or an error with the file and line.
fn fields<'a, const N: usize>(line: &'a str, file: &str, number: usize) -> Result<[&'a str; N], String> {
    let parts: Vec<&str> = line.split(':').collect();
    <[&str; N]>::try_from(parts).map_err(|p| format!("{file}:{number}: esperados {N} campos, vieram {}", p.len()))
}

/// The fields of a skill row: eight, and up to three more for fishing. Fewer than eight is an error.
fn skill_fields(line: &str, number: usize) -> Result<Vec<&str>, String> {
    let parts: Vec<&str> = line.split(':').collect();
    if (8..=11).contains(&parts.len()) {
        Ok(parts)
    } else {
        Err(format!("coleta-pericias.txt:{number}: esperados de 8 a 11 campos, vieram {}", parts.len()))
    }
}

/// A list of item or rod ids separated by commas, with no empty item.
fn id_list(text: &str, file: &str, number: usize) -> Result<Vec<u32>, String> {
    text.split(',').map(|id| num(id, file, number).map(|v| v as u32)).collect()
}

fn num(text: &str, file: &str, number: usize) -> Result<u64, String> {
    text.parse::<u64>().map_err(|_| format!("{file}:{number}: '{text}' não é número inteiro sem sinal"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_who_does_not_know_the_job_is_refused_even_for_a_level_zero_skill() {
        assert!(!meets_level(0, 0));
        assert_eq!(gather_time_ms(0, 0), None);
        assert_eq!(gather_quantity(0, 0, 7), None);
    }

    #[test]
    fn the_level_must_reach_the_minimum_of_the_skill() {
        assert!(meets_level(10, 10));
        assert!(!meets_level(9, 10));
        assert_eq!(gather_time_ms(9, 10), None);
        assert_eq!(gather_quantity(9, 10, 7), None);
    }

    #[test]
    fn the_time_starts_at_12_seconds_and_drops_100_ms_per_level_above_the_minimum() {
        assert_eq!(gather_time_ms(1, 0), Some(11_900));
        assert_eq!(gather_time_ms(10, 0), Some(11_000));
        assert_eq!(gather_time_ms(30, 10), Some(10_000));
        assert_eq!(gather_time_ms(100, 0), Some(2_000));
        assert_eq!(gather_time_ms(100, 100), Some(12_000));
    }

    #[test]
    fn the_time_never_wraps_when_the_difference_is_out_of_the_usual_range() {
        assert_eq!(gather_time_ms(255, 0), Some(0));
    }

    #[test]
    fn the_quantity_range_widens_by_one_every_five_levels_above_the_minimum() {
        // the bounds of the draw: 1 to 2 + difference / 5
        let bounds = |job, min| {
            let mut lo = i64::MAX;
            let mut hi = i64::MIN;
            for seed in 0..20_000u64 {
                let q = gather_quantity(job, min, seed).unwrap();
                lo = lo.min(q);
                hi = hi.max(q);
            }
            (lo, hi)
        };
        assert_eq!(bounds(1, 1), (1, 2));
        assert_eq!(bounds(4, 0), (1, 2));
        assert_eq!(bounds(5, 0), (1, 3));
        assert_eq!(bounds(9, 0), (1, 3));
        assert_eq!(bounds(10, 0), (1, 4));
        assert_eq!(bounds(100, 0), (1, 22));
    }

    #[test]
    fn the_quantity_draw_is_the_same_for_the_same_seed() {
        assert_eq!(gather_quantity(50, 20, 99), gather_quantity(50, 20, 99));
    }

    #[test]
    fn the_respawn_is_between_6_and_10_seconds_with_both_ends_drawn() {
        let mut lo = u64::MAX;
        let mut hi = 0;
        for seed in 0..20_000u64 {
            let r = respawn_ms(seed);
            assert!((RESPAWN_MIN_MS..=RESPAWN_MAX_MS).contains(&r));
            lo = lo.min(r);
            hi = hi.max(r);
        }
        assert_eq!((lo, hi), (RESPAWN_MIN_MS, RESPAWN_MAX_MS));
    }

    #[test]
    fn a_tool_by_kind_or_by_id() {
        let lumber = ToolRule::Kind(19);
        assert!(tool_matches(&lumber, Some(19), Some(777)));
        assert!(!tool_matches(&lumber, Some(21), Some(777)));
        assert!(!tool_matches(&lumber, None, None));

        let by_id = ToolRule::Ids(vec![1000, 1001]);
        assert!(tool_matches(&by_id, Some(5), Some(1001)));
        assert!(!tool_matches(&by_id, Some(19), Some(999)));
        assert!(!tool_matches(&by_id, None, None));
    }

    /// A fishing skill with invented numbers: the list of items and the rods are the ones of the test.
    fn fish_skill(min_level: u32, items: &[u32]) -> GatherSkill {
        GatherSkill {
            job: 9,
            min_level,
            item: items[0],
            xp: 35,
            respawn_min: 6_000,
            respawn_max: 10_000,
            kind: SkillKind::Fish,
            items: items.to_vec(),
            rods: vec![4_001],
        }
    }

    #[test]
    fn the_fishing_chance_follows_skill_level_and_the_hour() {
        assert_eq!(fish_chance(SkillKind::Gather, 50, 12), None, "gathering has no roll");
        assert_eq!(fish_chance(SkillKind::FishSure, 0, 12), Some(100.0));
        assert_eq!(fish_chance(SkillKind::Fish, 29, 12), Some(40.0));
        assert_eq!(fish_chance(SkillKind::Fish, 30, 12), Some(66.6));
        for hour in [23, 0, 1, 2, 6, 7, 8, 18, 19, 20] {
            assert_eq!(fish_chance(SkillKind::Fish, 30, hour), Some(100.0), "hour {hour}");
        }
        for hour in [3, 4, 5, 9, 10, 17, 21, 22] {
            assert_eq!(fish_chance(SkillKind::Fish, 30, hour), Some(66.6), "hour {hour}");
        }
        // The level check comes first: below level 30 the hour does not help.
        assert_eq!(fish_chance(SkillKind::Fish, 29, 0), Some(40.0));
    }

    #[test]
    fn a_roll_with_a_full_chance_always_works_and_a_partial_one_is_near_its_chance() {
        assert!((0..20_000u64).all(|seed| fish_succeeds(100.0, seed)));
        let hits = (0..20_000u64).filter(|seed| fish_succeeds(40.0, *seed)).count();
        // 40% of 20 000 is 8 000; the draw is fixed by the seeds, so the count is always the same.
        assert!((7_800..=8_200).contains(&hits), "{hits}");
        let hits = (0..20_000u64).filter(|seed| fish_succeeds(66.6, *seed)).count();
        assert!((13_100..=13_500).contains(&hits), "{hits}");
    }

    #[test]
    fn the_fishing_time_is_16_seconds_less_100_ms_a_level_and_halved_on_success() {
        assert_eq!(fish_time_ms(0, 0, false), None, "a character who does not know the job");
        assert_eq!(fish_time_ms(9, 10, true), None);
        assert_eq!(fish_time_ms(10, 10, false), Some(16_000));
        assert_eq!(fish_time_ms(10, 10, true), Some(8_000));
        assert_eq!(fish_time_ms(100, 0, false), Some(6_000));
        assert_eq!(fish_time_ms(100, 0, true), Some(3_000));
        assert_eq!(fish_time_ms(100, 75, false), Some(13_500));
        assert_eq!(fish_time_ms(100, 75, true), Some(6_750));
    }

    #[test]
    fn an_item_is_drawn_from_the_list_with_the_same_chance_for_each() {
        assert_eq!(fish_item(&[], 3), None);
        assert_eq!(fish_item(&[77], 3), Some(77));
        let mut counts = [0u32; 3];
        for seed in 0..30_000u64 {
            let item = fish_item(&[10, 20, 30], seed).expect("a list with items");
            counts[[10, 20, 30].iter().position(|i| *i == item).expect("from the list")] += 1;
        }
        for c in counts {
            assert!((9_500..=10_500).contains(&c), "{counts:?}");
        }
    }

    #[test]
    fn fishing_start_decides_the_success_and_the_time_together() {
        assert_eq!(fish_start(SkillKind::Gather, 50, 0, 12, 1), None);
        assert_eq!(fish_start(SkillKind::Fish, 9, 10, 12, 1), None);
        let sure = fish_start(SkillKind::FishSure, 50, 0, 12, 1).expect("a fishing");
        assert!(sure.success);
        assert_eq!(sure.duration_ms, fish_time_ms(50, 0, true).unwrap());
        for seed in 0..200u64 {
            let start = fish_start(SkillKind::Fish, 50, 0, 12, seed).expect("a fishing");
            assert_eq!(start.duration_ms, fish_time_ms(50, 0, start.success).unwrap());
        }
    }

    #[test]
    fn a_failed_fishing_gives_nothing_and_a_working_one_gives_an_item_and_its_xp() {
        let skill = fish_skill(0, &[1_782, 1_844]);
        assert_eq!(fish_catch(&skill, 9, false, 1, 1), None);
        let catch = fish_catch(&skill, 9, true, 5, 5).expect("a catch");
        assert!([1_782, 1_844].contains(&catch.item));
        assert_eq!(catch.xp, 35);
        // quantity: 1 to 2 + 9 / 5 = 3 at level 9 with no minimum
        assert!((1..=3).contains(&catch.quantity));
        let empty = GatherSkill { items: Vec::new(), ..fish_skill(0, &[1]) };
        assert_eq!(fish_catch(&empty, 9, true, 5, 5), None);
    }

    #[test]
    fn a_fishing_row_with_a_full_chance_catches_at_every_seed() {
        let skill = GatherSkill { kind: SkillKind::FishSure, ..fish_skill(0, &[2_187]) };
        assert!((0..500u64).all(|seed| {
            let start = fish_start(skill.kind, 1, skill.min_level, 12, seed).expect("starts");
            fish_catch(&skill, 1, start.success, seed, seed).is_some()
        }));
    }

    #[test]
    fn a_skill_uses_its_own_rods_or_the_job_tool() {
        let fish = fish_skill(0, &[1]);
        assert_eq!(fish.tool_rule(Some(&JobTool::Kind(19))), Some(ToolRule::Ids(vec![4_001])));
        let gather = GatherSkill { kind: SkillKind::Gather, rods: Vec::new(), ..fish_skill(0, &[1]) };
        assert_eq!(gather.tool_rule(Some(&JobTool::Kind(19))), Some(ToolRule::Kind(19)));
        assert_eq!(gather.tool_rule(Some(&JobTool::NoCheck)), None);
    }
}

#[cfg(test)]
mod table_tests {
    use super::*;

    // Invented numbers only: none of them is a value of the game.
    const SKILLS: &str = "9201:7:9301:1:9401:10:30:60\n9202:7:9302:5:9402:12:30:60\n";
    const TOOLS: &str = "7:type:19\n8:none\n";
    const ANIMS: &str = "9500:9301:633:1000\n";
    const XP: &str = "1:0\n2:50\n3:140\n";

    fn table() -> GatherTable {
        GatherTable::parse(SKILLS, TOOLS, ANIMS, XP).expect("synthetic tables read")
    }

    #[test]
    fn a_skill_is_found_by_skill_and_object() {
        let t = table();
        let s = t.skill(9201, 9301).expect("row");
        assert_eq!((s.job, s.min_level, s.item, s.xp, s.respawn_min, s.respawn_max), (7, 1, 9401, 10, 30, 60));
        assert!(t.skill(9201, 9302).is_none(), "the same skill on another object is another row");
        assert!(t.skill(9202, 9301).is_none());
    }

    #[test]
    fn the_woodcutter_and_the_miner_resources_come_back_after_six_to_ten_seconds() {
        let t = GatherTable::parse("6:2:1:0:303:10:6000:10000\n24:24:17:0:312:10:6000:10000\n", TOOLS, ANIMS, XP)
            .expect("rows read");
        for (skill, object, job) in [(6, 1, 2), (24, 17, 24)] {
            let s = t.skill(skill, object).expect("row");
            assert_eq!((s.job, s.respawn_min, s.respawn_max), (job, RESPAWN_MIN_MS, RESPAWN_MAX_MS));
        }
    }

    #[test]
    fn a_job_tool_is_a_type_or_no_check_and_a_missing_job_is_none() {
        let t = table();
        assert_eq!(t.job_tool(7), Some(&JobTool::Kind(19)));
        assert_eq!(t.job_tool(7).and_then(JobTool::rule), Some(ToolRule::Kind(19)));
        assert_eq!(t.job_tool(8), Some(&JobTool::NoCheck));
        assert_eq!(t.job_tool(8).and_then(JobTool::rule), None);
        assert_eq!(t.job_tool(99), None);
    }

    #[test]
    fn animation_times_by_graphic() {
        let t = table();
        assert_eq!(t.animation(9500), Some(Animation { object: 9301, in_use_ms: 633, readying_ms: 1000 }));
        assert_eq!(t.animation(9501), None);
    }

    #[test]
    fn job_xp_starts_at_level_one_and_ends_at_the_table() {
        let t = table();
        assert_eq!(t.job_xp(1), Some(0));
        assert_eq!(t.job_xp(3), Some(140));
        assert_eq!(t.job_xp(0), None, "there is no level zero");
        assert_eq!(t.job_xp(4), None);
    }

    #[test]
    fn a_repeated_skill_and_object_is_refused_with_its_line() {
        let err =
            GatherTable::parse("9201:7:9301:1:9401:10:30:60\n9201:7:9301:2:9401:10:30:60\n", "", "", "").unwrap_err();
        assert_eq!(err, "coleta-pericias.txt:2: perícia e objeto repetidos");
    }

    #[test]
    fn a_row_with_a_missing_field_is_refused_with_its_line() {
        let err = GatherTable::parse("9201:7:9301:1:9401:10:30\n", "", "", "").unwrap_err();
        assert_eq!(err, "coleta-pericias.txt:1: esperados de 8 a 11 campos, vieram 7");
    }

    #[test]
    fn a_text_that_is_not_a_number_is_refused() {
        let err = GatherTable::parse("9201:7:9301:x:9401:10:30:60\n", "", "", "").unwrap_err();
        assert_eq!(err, "coleta-pericias.txt:1: 'x' não é número inteiro sem sinal");
    }

    #[test]
    fn a_maximum_respawn_below_the_minimum_is_refused() {
        let err = GatherTable::parse("9201:7:9301:1:9401:10:60:30\n", "", "", "").unwrap_err();
        assert!(err.contains("reaparecimento máximo menor"), "{err}");
    }

    #[test]
    fn tool_lines_must_be_type_or_none() {
        assert!(GatherTable::parse("", "7:list:1\n", "", "").is_err());
        assert!(GatherTable::parse("", "7\n", "", "").is_err());
        assert!(GatherTable::parse("", "7:type:19\n7:none\n", "", "").is_err(), "a job twice is refused");
    }

    #[test]
    fn job_xp_must_count_from_one_without_gaps_and_never_fall() {
        assert!(GatherTable::parse("", "", "", "2:0\n").is_err());
        assert!(GatherTable::parse("", "", "", "1:0\n3:5\n").is_err());
        assert!(GatherTable::parse("", "", "", "1:10\n2:5\n").is_err());
    }

    #[test]
    fn blank_lines_are_skipped_and_a_missing_directory_gives_an_empty_table() {
        let t = GatherTable::parse("\n9201:7:9301:1:9401:10:30:60\n\n", "", "", "").expect("reads");
        assert!(t.skill(9201, 9301).is_some());
        assert_eq!(GatherTable::load(None), Ok(GatherTable::default()));
    }

    #[test]
    fn a_missing_file_in_the_directory_is_refused_with_its_path() {
        let dir = std::env::temp_dir().join("imp2-gather-missing-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let err = GatherTable::load(Some(&dir)).unwrap_err();
        assert!(err.contains("coleta-pericias.txt"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_row_of_eight_fields_is_a_gathering_row_with_its_item_as_the_only_item() {
        let t = table();
        let s = t.skill(9201, 9301).expect("row");
        assert_eq!(s.kind, SkillKind::Gather);
        assert_eq!(s.items, vec![9401]);
        assert!(s.rods.is_empty());
    }

    #[test]
    fn a_fishing_row_reads_its_kind_items_and_rods() {
        let t = GatherTable::parse("9301:36:9401:0:1782:5:6000:10000:fish:1782,1844,603:4001,4002\n", "", "", "")
            .expect("reads");
        let s = t.skill(9301, 9401).expect("row");
        assert_eq!((s.job, s.min_level, s.item, s.xp), (36, 0, 1782, 5));
        assert_eq!(s.kind, SkillKind::Fish);
        assert_eq!(s.items, vec![1782, 1844, 603]);
        assert_eq!(s.rods, vec![4001, 4002]);
        assert_eq!(s.tool_rule(None), Some(ToolRule::Ids(vec![4001, 4002])));
    }

    #[test]
    fn a_fishing_row_without_a_list_of_items_uses_its_item_and_the_sure_kind_is_read() {
        let t = GatherTable::parse("9301:36:9401:0:1782:5:6000:10000:fish-sure::4001\n", "", "", "").expect("reads");
        let s = t.skill(9301, 9401).expect("row");
        assert_eq!(s.kind, SkillKind::FishSure);
        assert_eq!(s.items, vec![1782]);
    }

    #[test]
    fn a_fishing_row_without_rods_or_with_an_unknown_kind_is_refused_with_its_line() {
        let no_rods = GatherTable::parse("9301:36:9401:0:1782:5:6000:10000:fish\n", "", "", "").unwrap_err();
        assert_eq!(no_rods, "coleta-pericias.txt:1: perícia de pesca sem vara");
        let kind = GatherTable::parse("9301:36:9401:0:1782:5:6000:10000:boat:1782:4001\n", "", "", "").unwrap_err();
        assert_eq!(kind, "coleta-pericias.txt:1: tipo 'boat' desconhecido (fish ou fish-sure)");
    }

    #[test]
    fn an_empty_or_broken_list_and_more_than_eleven_fields_are_refused() {
        assert!(GatherTable::parse("9301:36:9401:0:1782:5:6000:10000:fish:1782,:4001\n", "", "", "").is_err());
        assert!(GatherTable::parse("9301:36:9401:0:1782:5:6000:10000:fish:1782:4001,x\n", "", "", "").is_err());
        let extra = GatherTable::parse("9301:36:9401:0:1782:5:6000:10000:fish:1782:4001:9\n", "", "", "").unwrap_err();
        assert_eq!(extra, "coleta-pericias.txt:1: esperados de 8 a 11 campos, vieram 12");
    }
}
