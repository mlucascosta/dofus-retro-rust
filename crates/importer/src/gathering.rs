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
}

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
            skill_rows.push_str(&format!(
                "{skill}:{}:{object}:{}:{}:{}:{}:{}\n",
                gather.job, gather.min_level, gather.item, gather.xp, gather.respawn_min, gather.respawn_max
            ));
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

    Ok(Tables { skills: skill_rows, tools, animations, job_xp, warnings })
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
        },
    ))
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
}
