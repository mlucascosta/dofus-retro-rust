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
    between(RESPAWN_MIN_MS as i64, RESPAWN_MAX_MS as i64, seed) as u64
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
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let span = (high - low + 1) as u64;
    low + (z % span) as i64
}

/// One gathering skill of one resource object: what a character gets from it (`coleta-pericias.txt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GatherSkill {
    pub job: u32,
    pub min_level: u32,
    pub item: u32,
    pub xp: u64,
    pub respawn_min: u64,
    pub respawn_max: u64,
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
            let [skill, job, object, min_level, item, xp, respawn_min, respawn_max] =
                fields::<8>(line, "coleta-pericias.txt", number)?;
            let key =
                (num(skill, "coleta-pericias.txt", number)? as u32, num(object, "coleta-pericias.txt", number)? as u32);
            let gather = GatherSkill {
                job: num(job, "coleta-pericias.txt", number)? as u32,
                min_level: num(min_level, "coleta-pericias.txt", number)? as u32,
                item: num(item, "coleta-pericias.txt", number)? as u32,
                xp: num(xp, "coleta-pericias.txt", number)?,
                respawn_min: num(respawn_min, "coleta-pericias.txt", number)?,
                respawn_max: num(respawn_max, "coleta-pericias.txt", number)?,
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
    pub fn skill(&self, skill: u32, object: u32) -> Option<GatherSkill> {
        self.skills.get(&(skill, object)).copied()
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
        assert_eq!(err, "coleta-pericias.txt:1: esperados 8 campos, vieram 7");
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
}
