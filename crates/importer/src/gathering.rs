//! The gathering tables (spec 45 §9, spec 46 §8): the skill of each resource, its job, its tool, its animation times and
//! the experience of each job level. They are read from a [`Script`] that has the data files loaded, and rendered as
//! the text files the server reads. Nothing here runs the game's code: the reader only collects the values.

use std::collections::{BTreeMap, BTreeSet};

use crate::scripts::{Script, Table, Value};

/// The four text files of the gathering tables, and the warnings found on the way.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Tables {
    pub skills: String,
    pub tools: String,
    pub animations: String,
    pub job_xp: String,
    /// `graphic:object:skill,skill`: what each workshop object offers (spec 46 §10.2).
    pub benches: String,
    pub warnings: Vec<String>,
}

/// One gathering skill as a job list gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Gather {
    /// The object the job list names (`obj`), when the name resolves to a definition: the rows still follow the
    /// object's own list, so this is only checked, for the warnings.
    named_object: Option<i64>,
    job: i64,
    min_level: i64,
    item: i64,
    xp: i64,
    respawn_min: i64,
    respawn_max: i64,
    /// Set only for a fishing skill: its kind, its list of items and its rods (spec 46 §9).
    fishing: Option<Fishing>,
}

/// The fields a fishing row adds (spec 46 §9): `fish` or `fish-sure`, the items it draws from, and the rods it accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Fishing {
    kind: &'static str,
    items: Vec<i64>,
    rods: Vec<i64>,
}

/// The fishing skill that always works. The game's chance rule is a function the reader skips, so this one is marked
/// here, by its skill number, as the rule says (spec 46 §9, P21).
const SURE_FISHING_SKILL: i64 = 136;

/// Renders the four tables from a script that has the data files loaded.
pub fn render(script: &Script) -> Result<Tables, String> {
    let resource_type =
        script.global("ResourceObjectType").and_then(Value::as_int).ok_or("falta ResourceObjectType")?;
    let mut warnings = Vec::new();

    // Which resource objects carry which skill, in the order the objects were defined.
    let mut object_skills: Vec<(i64, Vec<i64>)> = Vec::new();
    for call in script.calls("RegisterIODef") {
        let (Some(id), Some(kind)) =
            (call.args.first().and_then(Value::as_int), call.args.get(1).and_then(Value::as_int))
        else {
            warnings.push(format!("linha {}: definição de objeto sem número", call.line));
            continue;
        };
        if kind != resource_type {
            continue;
        }
        let skills = call
            .args
            .get(2)
            .and_then(Value::as_table)
            .map(|t| t.positional().into_iter().filter_map(Value::as_int).collect())
            .unwrap_or_default();
        if object_skills.iter().any(|(o, _)| *o == id) {
            warnings.push(format!("objeto {id} definido duas vezes; vale a primeira definição"));
            continue;
        }
        object_skills.push((id, skills));
    }

    // Skill to gathering rule. A skill registered twice keeps the last registration, as the game does.
    let mut gathers: BTreeMap<i64, Gather> = BTreeMap::new();
    let mut job_tools: BTreeMap<i64, Option<i64>> = BTreeMap::new();
    for call in script.calls("registerGatherJobSkills") {
        let Some(job) = call.args.first().and_then(Value::as_int) else {
            warnings.push(format!("linha {}: ofício de coleta sem número", call.line));
            continue;
        };
        let tool_type =
            call.args.get(1).and_then(Value::as_table).and_then(|t| t.get("toolType")).and_then(Value::as_int);
        job_tools.insert(job, tool_type);
        let Some(list) = call.args.get(2).and_then(Value::as_table) else {
            warnings.push(format!("linha {}: lista de perícias do ofício {job} ausente", call.line));
            continue;
        };
        for entry in list.positional() {
            let Some(entry) = entry.as_table() else {
                warnings.push(format!("ofício {job}: entrada de perícia que não é tabela"));
                continue;
            };
            match read_gather(job, entry) {
                Ok((skill, gather)) => {
                    if let Some(old) = gathers.insert(skill, gather.clone()) {
                        if old.job != gather.job || old.min_level != gather.min_level {
                            warnings.push(format!(
                                "perícia {skill} repetida (ofício {}, nível {}); vale a última (ofício {}, nível {})",
                                old.job, old.min_level, gather.job, gather.min_level
                            ));
                        }
                    }
                }
                Err(message) => warnings.push(format!("ofício {job}: {message}")),
            }
        }
    }

    // Fishing skills of the fisher's own list. They use the same rows and the same objects as the gathering ones.
    for (skill, gather) in read_fishing(script, &mut warnings) {
        if gathers.insert(skill, gather).is_some() {
            warnings.push(format!("perícia {skill} de pesca também é de coleta; vale a pesca"));
        }
    }

    // Skill rows: one per (skill, resource object) pair the object's own list gives.
    let mut skill_rows = String::new();
    let mut used_objects: BTreeSet<i64> = BTreeSet::new();
    for (skill, gather) in &gathers {
        let mut objects: Vec<i64> =
            object_skills.iter().filter(|(_, skills)| skills.contains(skill)).map(|(o, _)| *o).collect();
        objects.sort_unstable();
        if objects.is_empty() {
            warnings.push(format!("perícia {skill} sem objeto de recurso: fica de fora"));
            continue;
        }
        if let Some(named) = gather.named_object {
            if !objects.contains(&named) {
                warnings.push(format!(
                    "perícia {skill} (ofício {}): o objeto que a lista nomeia ({named}) não traz a perícia; valem os objetos {objects:?}",
                    gather.job
                ));
            }
        }
        for object in objects {
            used_objects.insert(object);
            let base = format!(
                "{skill}:{}:{object}:{}:{}:{}:{}:{}",
                gather.job, gather.min_level, gather.item, gather.xp, gather.respawn_min, gather.respawn_max
            );
            match &gather.fishing {
                None => skill_rows.push_str(&format!("{base}\n")),
                Some(f) => {
                    skill_rows.push_str(&format!("{base}:{}:{}:{}\n", f.kind, csv(&f.items), csv(&f.rods)));
                }
            }
        }
    }

    // Tools: a job with a tool type checks it; a job with a list of ids (or none) does not check it here.
    let mut tools = String::new();
    for (job, tool_type) in &job_tools {
        match tool_type {
            Some(kind) => tools.push_str(&format!("{job}:type:{kind}\n")),
            None => tools.push_str(&format!("{job}:none\n")),
        }
    }

    // Animation times for the graphics of the used objects.
    let gfx_object = gfx_to_object(script);
    let mut anim: BTreeMap<i64, (i64, i64, i64)> = BTreeMap::new();
    for call in script.calls("RegisterAnimation") {
        let (Some(gfx), Some(states)) =
            (call.args.first().and_then(Value::as_int), call.args.get(2).and_then(Value::as_table))
        else {
            continue;
        };
        let in_use = state_duration(states, "inuse");
        let readying = state_duration(states, "readying");
        if let (Some(in_use), Some(readying)) = (in_use, readying) {
            anim.insert(gfx, (gfx_object.get(&gfx).copied().unwrap_or(-1), in_use, readying));
        }
    }
    let mut animations = String::new();
    for (gfx, (object, in_use, readying)) in &anim {
        if used_objects.contains(object) {
            animations.push_str(&format!("{gfx}:{object}:{in_use}:{readying}\n"));
        }
    }
    for object in &used_objects {
        if !anim.values().any(|(o, _, _)| o == object) {
            warnings.push(format!("objeto {object} sem tempo de animação: a troca não volta sozinha"));
        }
    }

    // Workshop objects: the craft skills each one offers, by the graphic of its sprite.
    let tools_type = script.global("JobToolsObjectType").and_then(Value::as_int);
    let mut bench_skills: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for call in script.calls("RegisterIODef") {
        let (Some(id), Some(kind)) =
            (call.args.first().and_then(Value::as_int), call.args.get(1).and_then(Value::as_int))
        else {
            continue;
        };
        let skills: Vec<i64> = call
            .args
            .get(2)
            .and_then(Value::as_table)
            .map(|t| t.positional().into_iter().filter_map(Value::as_int).collect())
            .unwrap_or_default();
        if Some(kind) == tools_type && !skills.is_empty() {
            bench_skills.entry(id).or_insert(skills);
        }
    }
    let mut benches = String::new();
    for (gfx, object) in &gfx_object {
        if let Some(skills) = bench_skills.get(object) {
            benches.push_str(&format!("{gfx}:{object}:{}\n", csv(skills)));
        }
    }

    // Experience of each job level, from the table the data gives (level 1 is the first value).
    let mut job_xp = String::new();
    match script.path("JobLevelExp").and_then(Value::as_table) {
        Some(t) => {
            for (i, v) in t.positional().into_iter().enumerate() {
                match v.as_int() {
                    Some(xp) => job_xp.push_str(&format!("{}:{xp}\n", i + 1)),
                    None => return Err(format!("experiência do nível {} não é número", i + 1)),
                }
            }
        }
        None => return Err("falta a tabela JobLevelExp".into()),
    }

    Ok(Tables { skills: skill_rows, tools, animations, job_xp, benches, warnings })
}

fn read_gather(job: i64, entry: &Table) -> Result<(i64, Gather), String> {
    let named_object = entry.get("obj").and_then(Value::as_call).and_then(|c| c.args.first()).and_then(Value::as_int);
    let int = |key: &str| -> Result<i64, String> {
        entry.get(key).and_then(Value::as_int).ok_or_else(|| format!("perícia sem {key} numérico"))
    };
    let skill = int("id")?;
    let respawn = entry
        .get("respawn")
        .and_then(Value::as_table)
        .ok_or_else(|| format!("perícia {skill} sem reaparecimento"))?
        .positional();
    let (Some(min), Some(max)) = (respawn.first().and_then(|v| v.as_int()), respawn.get(1).and_then(|v| v.as_int()))
    else {
        return Err(format!("perícia {skill}: reaparecimento sem dois números"));
    };
    Ok((
        skill,
        Gather {
            named_object,
            job,
            min_level: int("minLvl")?,
            item: int("itemID")?,
            xp: int("xp")?,
            respawn_min: min,
            respawn_max: max,
            fishing: None,
        },
    ))
}

/// The fishing skills of the fisher's list, read from its file's top-level locals. The fisher's file must be the last
/// one that defines `gatherSkills` and `toolIDs` (spec 46 §9, P16): otherwise the locals are another job's, and the
/// rows that carry `fishes` are missing, which is a warning.
fn read_fishing(script: &Script, warnings: &mut Vec<String>) -> Vec<(i64, Gather)> {
    let Some(list) = script.local("gatherSkills").and_then(Value::as_table) else {
        warnings.push("pesca: falta a lista gatherSkills do arquivo da pesca (ver spec 46 P16)".into());
        return Vec::new();
    };
    let fishing_entries: Vec<&Table> = list
        .positional()
        .into_iter()
        .filter_map(Value::as_table)
        .filter(|entry| entry.get("fishes").is_some())
        .collect();
    if fishing_entries.is_empty() {
        warnings.push("pesca: gatherSkills não traz perícias de pesca (ler o arquivo da pesca por último)".into());
        return Vec::new();
    }
    let Some(job) = script.global("FishermanJob").and_then(Value::as_int) else {
        warnings.push("pesca: falta FishermanJob (ler o arquivo de ofícios antes)".into());
        return Vec::new();
    };
    let default_rods = script.local("toolIDs").and_then(Value::as_table).map(|t| int_values(t.positional()));
    let mut out = Vec::new();
    for entry in fishing_entries {
        match read_fish_skill(job, entry, default_rods.as_deref()) {
            Ok(row) => out.push(row),
            Err(message) => warnings.push(format!("pesca: {message}")),
        }
    }
    out
}

fn read_fish_skill(job: i64, entry: &Table, default_rods: Option<&[i64]>) -> Result<(i64, Gather), String> {
    let named_object = entry.get("obj").and_then(Value::as_call).and_then(|c| c.args.first()).and_then(Value::as_int);
    let int = |key: &str| -> Result<i64, String> {
        entry.get(key).and_then(Value::as_int).ok_or_else(|| format!("perícia de pesca sem {key} numérico"))
    };
    let skill = int("id")?;
    let respawn = entry
        .get("respawn")
        .and_then(Value::as_table)
        .ok_or_else(|| format!("perícia {skill} sem reaparecimento"))?
        .positional();
    let (Some(min), Some(max)) = (respawn.first().and_then(|v| v.as_int()), respawn.get(1).and_then(|v| v.as_int()))
    else {
        return Err(format!("perícia {skill}: reaparecimento sem dois números"));
    };
    let raw = entry.get("fishes").and_then(Value::as_table).map(Table::positional).unwrap_or_default();
    let items = int_values(raw.clone());
    if items.len() != raw.len() {
        return Err(format!("perícia {skill}: lista de peixes com valor que não é número"));
    }
    let Some(&first) = items.first() else {
        return Err(format!("perícia {skill} sem peixes"));
    };
    let rods = match entry.get("toolID") {
        Some(v) => vec![v.as_int().ok_or_else(|| format!("perícia {skill}: vara que não é número"))?],
        None => default_rods.map(<[i64]>::to_vec).unwrap_or_default(),
    };
    if rods.is_empty() {
        return Err(format!("perícia {skill} sem vara (sem toolID e sem toolIDs)"));
    }
    let kind = if skill == SURE_FISHING_SKILL { "fish-sure" } else { "fish" };
    Ok((
        skill,
        Gather {
            named_object,
            job,
            min_level: int("minLvl")?,
            item: first,
            xp: int("xp")?,
            respawn_min: min,
            respawn_max: max,
            fishing: Some(Fishing { kind, items, rods }),
        },
    ))
}

/// The integer values of a list, leaving out the ones that are not whole numbers.
fn int_values(values: Vec<&Value>) -> Vec<i64> {
    values.into_iter().filter_map(Value::as_int).collect()
}

/// A list of numbers as the text files write it: separated by commas, with no spaces.
fn csv(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

/// The duration of one state of an animation table (`duration`), when the state has one.
fn state_duration(states: &Table, state: &str) -> Option<i64> {
    states.get(state)?.as_table()?.get("duration")?.as_int()
}

/// Graphic to resource object, from the table the data keeps for it.
fn gfx_to_object(script: &Script) -> BTreeMap<i64, i64> {
    let mut out = BTreeMap::new();
    if let Some(t) = script.local("GfxToObjectId").and_then(Value::as_table) {
        for (key, value) in &t.entries {
            if let (crate::scripts::Key::Int(gfx), Some(object)) = (key, value.as_int()) {
                out.insert(*gfx, object);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small invented set of data: two jobs, one skill repeated, one skill with no object, a graphic per object.
    const DATA: &str = "
ResourceObjectType = 1
Objects = {}
Objects.Ash = RegisterIODef(1, ResourceObjectType, {6})
Objects.Iron = RegisterIODef(17, ResourceObjectType, {24})
Objects.Dolomite = RegisterIODef(113, ResourceObjectType, {161})
Objects.Flax = RegisterIODef(42, ResourceObjectType, {50, 68}, true)
Objects.Wheat = RegisterIODef(38, ResourceObjectType, {45}, true)
Objects.Wheat = RegisterIODef(63, ResourceObjectType, {}, true)
Objects.Chest = RegisterIODef(90, 2, {45})
";

    const JOBS: &str = "
LumberjackJob = 2
MinerJob = 24
FarmerJob = 28
AlchemistJob = 26
";

    const GATHER: &str = "
local jobID = LumberjackJob
local toolType = 19
local gatherSkills = {
    {id=6,  obj=Objects.Ash,  minLvl=0, itemID=303, xp=10, respawn={6000, 10000} },
}
registerGatherJobSkills(jobID, {toolType=toolType}, gatherSkills)
";

    const MINER: &str = "
local jobID = MinerJob
local toolType = 21
local gatherSkills = {
    {id=24,  obj=Objects.Iron,      minLvl=0,   itemID=312,  xp=10, respawn={6000, 10000} },
    {id=161, obj=Objects.Bauxite,   minLvl=70,  itemID=446,  xp=45, respawn={6000, 10000} },
    {id=161, obj=Objects.Dolomite,  minLvl=100, itemID=7033, xp=50, respawn={6000, 10000} },
    {id=99,  obj=Objects.Nothing,   minLvl=0,   itemID=1,    xp=1,  respawn={6000, 10000} },
}
registerGatherJobSkills(jobID, {toolType=toolType}, gatherSkills)
";

    const FARMER: &str = "
local jobID = FarmerJob
local toolType = 22
local gatherSkills = {
    {id=45, obj=Objects.Wheat, minLvl=0,  itemID=289, xp=10, respawn={6000, 10000} },
    {id=50, obj=Objects.Flax,  minLvl=40, itemID=423, xp=30, respawn={6000, 10000} },
}
registerGatherJobSkills(jobID, {toolType=toolType}, gatherSkills)
";

    const ALCHEMIST: &str = "
local jobID = AlchemistJob
local toolIDs = {1473}
local gatherSkills = {
    {id=68, obj=Objects.Flax, minLvl=0, itemID=421, xp=10, respawn={6000, 10000} },
}
registerGatherJobSkills(jobID, {toolIDs=toolIDs}, gatherSkills)
";

    const ANIMATIONS: &str = "
AnimStates = { READY = 'ready', LOCKED = 'locked', IN_USE = 'inuse', NOT_READY = 'notready', READYING = 'readying' }
local oreSG = {
    [AnimStates.READY] = {frame=1, interactive=true},
    [AnimStates.IN_USE] = {frame=3, duration=633, next=AnimStates.NOT_READY},
    [AnimStates.READYING] = {frame=5, duration=1000, next=AnimStates.READY}
}
RegisterAnimation(7520, AnimStates.READY, oreSG)
local treeSG = {
    [AnimStates.IN_USE] = {frame=3, duration=1033, next=AnimStates.NOT_READY},
    [AnimStates.READYING] = {frame=5, duration=1033, next=AnimStates.READY}
}
RegisterAnimation(7500, AnimStates.READY, treeSG)
RegisterAnimation(7526, AnimStates.READY, oreSG)
";

    const GRAPHICS: &str = "
local GfxToObjectId = {
    [7500] = 1,
    [7520] = 17,
    [7526] = 24,
    [7524] = 113,
}
";

    const EXPERIENCE: &str = "
MaxJobLevel = 3
JobLevelExp = { 0, 50, 140 }
";

    fn script(extra_tool_files: &[&str]) -> Script {
        let mut s = Script::new();
        let mut files = vec![JOBS, DATA, GRAPHICS, ANIMATIONS, EXPERIENCE, GATHER, MINER, FARMER];
        files.extend_from_slice(extra_tool_files);
        for f in files {
            let skipped = s.run(f).expect("synthetic data reads");
            assert!(skipped.is_empty(), "{skipped:?}");
        }
        s
    }

    #[test]
    fn skill_rows_follow_the_object_lists_and_the_last_registration() {
        let t = render(&script(&[])).expect("renders");
        // Skill 161 keeps the last registration (Dolomite, level 100). Skill 99 has no object and is left out.
        assert_eq!(
            t.skills,
            "6:2:1:0:303:10:6000:10000\n\
             24:24:17:0:312:10:6000:10000\n\
             45:28:38:0:289:10:6000:10000\n\
             50:28:42:40:423:30:6000:10000\n\
             161:24:113:100:7033:50:6000:10000\n"
        );
        assert!(t.warnings.iter().any(|w| w.contains("perícia 161 repetida")), "{:?}", t.warnings);
        assert!(t.warnings.iter().any(|w| w.contains("perícia 99 sem objeto")), "{:?}", t.warnings);
    }

    #[test]
    fn workshop_objects_give_their_craft_skills_by_graphic() {
        let mut s = script(&[]);
        s.run("JobToolsObjectType = 2\nObjects.Table = RegisterIODef(11, JobToolsObjectType, {13, 14})\n").unwrap();
        s.run("local GfxToObjectId = { [7011] = 11, [7500] = 1 }\n").unwrap();
        let t = render(&s).expect("renders");
        assert_eq!(t.benches, "7011:11:13,14\n");
    }

    #[test]
    fn a_skill_on_two_objects_gives_one_row_each_sorted_by_object() {
        let mut s = script(&[]);
        // Object 42 (the flax) and a second flax object carry skill 50 too.
        s.run("Objects.Second = RegisterIODef(44, ResourceObjectType, {50}, true)\n").unwrap();
        let t = render(&s).expect("renders");
        assert!(t.skills.contains("50:28:42:40:423:30:6000:10000\n50:28:44:40:423:30:6000:10000\n"), "{}", t.skills);
    }

    #[test]
    fn the_non_resource_object_of_the_same_skill_is_not_used() {
        let t = render(&script(&[])).expect("renders");
        assert!(!t.skills.contains(":90:"), "a chest (type 2) is not a resource: {}", t.skills);
    }

    #[test]
    fn tools_give_the_type_or_none_when_the_job_uses_a_list() {
        let t = render(&script(&[ALCHEMIST])).expect("renders");
        assert_eq!(t.tools, "2:type:19\n24:type:21\n26:none\n28:type:22\n");
    }

    #[test]
    fn animation_times_are_kept_for_graphics_of_used_objects_only() {
        let t = render(&script(&[])).expect("renders");
        // 7500 (tree, object 1) and 7520 (ore, object 17) are used. 7526 is an ore of object 24, which is not a row here.
        assert_eq!(t.animations, "7500:1:1033:1033\n7520:17:633:1000\n");
        assert!(t.warnings.iter().any(|w| w.contains("objeto 113 sem tempo de animação")), "{:?}", t.warnings);
    }

    #[test]
    fn job_experience_lists_each_level_from_one() {
        let t = render(&script(&[])).expect("renders");
        assert_eq!(t.job_xp, "1:0\n2:50\n3:140\n");
    }

    #[test]
    fn a_missing_table_is_an_error_not_a_guess() {
        let mut s = Script::new();
        s.run(JOBS).unwrap();
        s.run(DATA).unwrap();
        assert!(render(&s).is_err());
    }

    #[test]
    fn a_repeated_object_definition_keeps_the_first() {
        let mut s = script(&[]);
        s.run("Objects.Again = RegisterIODef(1, ResourceObjectType, {77})\n").unwrap();
        let t = render(&s).expect("renders");
        assert!(t.warnings.iter().any(|w| w.contains("objeto 1 definido duas vezes")), "{:?}", t.warnings);
        assert!(!t.skills.contains(":77:") && t.skills.contains("6:2:1:"), "{}", t.skills);
    }

    /// Two fishing objects: a snapper (skill 136) and a small fish (skill 124). Invented numbers only.
    const FISHING_OBJECTS: &str = "
Objects.Snapper = RegisterIODef(100, ResourceObjectType, {136})
Objects.SmallFish = RegisterIODef(75, ResourceObjectType, {124})
";

    /// The fisher's list, with its own rods list. It is run after the other jobs, so its locals are the ones read.
    const FISHER: &str = "
FishermanJob = 36
local toolIDs = {596, 1860}
local gatherSkills = {
    {id=136, obj=Objects.Snapper,   xp=5,  minLvl=0, respawn={6000, 10000}, fishes={2187}, toolID = 2188 },
    {id=124, obj=Objects.SmallFish, xp=10, minLvl=0, respawn={6000, 10000}, fishes={1782, 1844, 603} },
}
";

    /// A fisher's list without a rods list and without the rod of the first skill: the second skill has no rod.
    const FISHER_NO_RODS: &str = "
FishermanJob = 36
local gatherSkills = {
    {id=136, obj=Objects.Snapper,   xp=5,  minLvl=0, respawn={6000, 10000}, fishes={2187}, toolID = 2188 },
    {id=124, obj=Objects.SmallFish, xp=10, minLvl=0, respawn={6000, 10000}, fishes={1782} },
}
";

    #[test]
    fn fishing_rows_follow_the_object_lists_and_carry_their_items_and_rods() {
        let t = render(&script(&[FISHING_OBJECTS, FISHER])).expect("renders");
        assert!(t.skills.contains("124:36:75:0:1782:10:6000:10000:fish:1782,1844,603:596,1860\n"), "{}", t.skills);
        // The snapper always works, and its only rod is its own.
        assert!(t.skills.contains("136:36:100:0:2187:5:6000:10000:fish-sure:2187:2188\n"), "{}", t.skills);
        // Gathering rows keep their eight fields.
        assert!(t.skills.contains("6:2:1:0:303:10:6000:10000\n"), "{}", t.skills);
        assert!(!t.warnings.iter().any(|w| w.starts_with("pesca")), "{:?}", t.warnings);
    }

    #[test]
    fn the_fishing_rows_are_read_back_by_the_game_table_reader() {
        let t = render(&script(&[FISHING_OBJECTS, FISHER])).expect("renders");
        let table = game_server::jobs::GatherTable::parse(&t.skills, "", "", "").expect("the rows read");
        let fish = table.skill(124, 75).expect("the small fish row");
        assert_eq!(fish.kind, game_server::jobs::SkillKind::Fish);
        assert_eq!(fish.items, vec![1782, 1844, 603]);
        assert_eq!(fish.rods, vec![596, 1860]);
        let sure = table.skill(136, 100).expect("the snapper row");
        assert_eq!(sure.kind, game_server::jobs::SkillKind::FishSure);
        assert_eq!(sure.rods, vec![2188]);
        assert!(table.skill(6, 1).expect("the gathering row").rods.is_empty());
    }

    #[test]
    fn a_fishing_skill_without_any_rod_is_left_out_with_a_warning() {
        let t = render(&script(&[FISHING_OBJECTS, FISHER_NO_RODS])).expect("renders");
        assert!(
            t.warnings.iter().any(|w| w == "pesca: perícia 124 sem vara (sem toolID e sem toolIDs)"),
            "{:?}",
            t.warnings
        );
        assert!(!t.skills.contains("124:36:"), "{}", t.skills);
        assert!(t.skills.contains("136:36:100:0:2187:5:6000:10000:fish-sure:2187:2188\n"), "{}", t.skills);
    }

    #[test]
    fn a_fisher_list_that_is_not_the_last_one_read_gives_no_fishing_rows_and_a_warning() {
        // The gathering list runs after the fisher's file, so its locals replace the fisher's.
        let t = render(&script(&[FISHING_OBJECTS, FISHER, GATHER])).expect("renders");
        assert!(t.warnings.iter().any(|w| w.contains("gatherSkills não traz perícias de pesca")), "{:?}", t.warnings);
        assert!(!t.skills.contains(":fish"), "{}", t.skills);
    }

    #[test]
    fn a_fisher_file_without_the_job_id_gives_no_fishing_rows_and_a_warning() {
        let without_job = FISHER_NO_RODS.replace("FishermanJob = 36", "");
        let t = render(&script(&[FISHING_OBJECTS, without_job.as_str()])).expect("renders");
        assert!(t.warnings.iter().any(|w| w.contains("falta FishermanJob")), "{:?}", t.warnings);
        assert!(!t.skills.contains(":fish"), "{}", t.skills);
    }
}
