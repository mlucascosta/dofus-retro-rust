//! `retro-importer`: reads MySQL dumps of the server's own data and the game's data scripts, in order, and writes the
//! lab's data tables.
//!
//! Without `--out` it only checks: it reads the input and reports what it would write. A table with any error is not
//! written, the other tables still are, and the command exits with code 1 when a table was refused.

use importer::scripts::Script;
use importer::{
    catalogs, check, chests, data_dir, drops, dungeons, experience, gathering, groups, houses, items, monsters,
    paddocks, pets, recipes, spells, store, zaaps,
};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: retro-importer [--dump FILE ...] [--scripts INIT_FILE] [--out DIR] [--only LIST] [--check]";

/// Every table the importer knows, and the input each one needs.
const TABLES: &[&str] = &[
    "spells",
    "monsters",
    "groups",
    "experience",
    "gathering",
    "drops",
    "recipes",
    "items",
    "zaaps",
    "dungeons",
    "pets",
    "paddocks",
    "houses",
    "chests",
    "catalogs",
];

#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    dumps: Vec<PathBuf>,
    scripts: Option<PathBuf>,
    out: Option<PathBuf>,
    only: Vec<String>,
    /// Also compare the rows read from the dump with the lines written, table by table.
    check: bool,
}

fn needs_dump(table: &str) -> bool {
    matches!(
        table,
        "spells"
            | "monsters"
            | "groups"
            | "drops"
            | "recipes"
            | "items"
            | "zaaps"
            | "pets"
            | "paddocks"
            | "houses"
            | "chests"
            | "catalogs"
    )
}

/// The tables read from the data scripts. The groups take their numbers from the scripts and their grade numbers
/// from the dump's monster table, so they need both.
fn needs_scripts(table: &str) -> bool {
    matches!(table, "experience" | "gathering" | "groups" | "zaaps" | "dungeons")
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = |flag: &str| rest.next().cloned().ok_or_else(|| format!("{flag} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--dump" => options.dumps.push(PathBuf::from(value("--dump")?)),
            "--scripts" => options.scripts = Some(PathBuf::from(value("--scripts")?)),
            "--out" => options.out = Some(PathBuf::from(value("--out")?)),
            "--check" => options.check = true,
            "--only" => options.only.extend(value("--only")?.split(',').map(|s| s.trim().to_string())),
            other => return Err(format!("unknown argument {other}\n{USAGE}")),
        }
    }
    if options.check && options.dumps.is_empty() {
        return Err(format!("--check needs --dump\n{USAGE}"));
    }
    if options.dumps.is_empty() && options.scripts.is_none() {
        return Err(format!("no dump or scripts folder given\n{USAGE}"));
    }
    if options.only.is_empty() {
        // Every table whose input was given.
        options.only = TABLES
            .iter()
            .filter(|t| {
                (!needs_dump(t) || !options.dumps.is_empty()) && (!needs_scripts(t) || options.scripts.is_some())
            })
            .map(|t| t.to_string())
            .collect();
    }
    for name in &options.only {
        if !TABLES.contains(&name.as_str()) {
            return Err(format!("table {name} is not supported"));
        }
        if needs_dump(name) && options.dumps.is_empty() {
            return Err(format!("table {name} needs --dump"));
        }
        if needs_scripts(name) && options.scripts.is_none() {
            return Err(format!("table {name} needs --scripts"));
        }
    }
    Ok(options)
}

/// Writes each file of a table into the folder, creating the folder when it is missing.
fn write_files(dir: &Path, files: &[(&str, &str)]) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, text) in files {
        let path = dir.join(name);
        fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn spells_step(converted: &Result<spells::SpellFiles, Vec<String>>, out: Option<&Path>) -> Result<(), String> {
    let files = match converted {
        Ok(files) => files,
        Err(errors) => {
            for e in errors {
                eprintln!("spells: {e}");
            }
            return Err(format!("spells: {} error(s), nothing written for spells", errors.len()));
        }
    };
    for skipped in &files.skipped {
        println!("spells: left out (the reference cannot read it either): {skipped}");
    }
    println!(
        "spells: {} spells, {} levels (feiticos.txt {} lines, feiticos-criticos.txt {}, feiticos-alvos.txt {}, feiticos-tipos.txt {})",
        files.spells,
        files.levels,
        files.feiticos.lines().count(),
        files.criticos.lines().count(),
        files.alvos.lines().count(),
        files.tipos.lines().count()
    );
    if let Some(out) = out {
        // The server reads the class file too. No class-to-spell table is in the dump (spec 46, P-S2), so it is empty.
        write_files(
            out,
            &[
                ("feiticos.txt", &files.feiticos),
                ("feiticos-criticos.txt", &files.criticos),
                ("feiticos-alvos.txt", &files.alvos),
                ("feiticos-tipos.txt", &files.tipos),
                ("feiticos-nivel.txt", &files.niveis),
                ("feiticos-classe.txt", ""),
            ],
        )?;
        println!("spells: written to {}", out.display());
    }
    Ok(())
}

/// The `(spell, level)` pairs of the spell files: the pairs a monster may carry (spec 46 §6.10).
fn spell_levels(feiticos: &str) -> HashSet<(i64, i64)> {
    feiticos
        .lines()
        .filter_map(|line| {
            let mut fields = line.split(':');
            Some((fields.next()?.parse().ok()?, fields.next()?.parse().ok()?))
        })
        .collect()
}

/// Reads the monster table. The files are written only when `write` is set (the groups need the grade numbers either
/// way), and the converted files are given back for the groups.
fn monsters_step(
    store: &store::Store,
    converted: &Result<spells::SpellFiles, Vec<String>>,
    out: Option<&Path>,
    write: bool,
) -> Result<monsters::MonsterFiles, String> {
    let Ok(spell_files) = converted else {
        return Err("monsters: the spell table has errors, so the spell pairs cannot be checked".to_string());
    };
    let known = spell_levels(&spell_files.feiticos);
    let files = match monsters::convert(store, &known) {
        Ok(files) => files,
        Err(errors) => {
            for e in &errors {
                eprintln!("monsters: {e}");
            }
            return Err(format!("monsters: {} error(s), nothing written for monsters", errors.len()));
        }
    };
    if !write {
        return Ok(files);
    }
    for warning in &files.warnings {
        println!("monsters: {warning}");
    }
    println!("monsters: {} monsters, {} grades", files.monsters, files.grades);
    if let Some(out) = out {
        write_files(
            out,
            &[
                ("monstros.txt", &files.templates),
                ("monstros-fichas.txt", &files.sheets),
                ("monstros-recompensas.txt", &files.rewards),
            ],
        )?;
        println!("monsters: written to {}", out.display());
    }
    Ok(files)
}

/// Writes the drops (spec 46 P-S4): the objects that have a model and the monsters that have a sheet are the ones kept.
fn drops_step(store: &store::Store, monsters: &monsters::MonsterFiles, out: Option<&Path>) -> Result<(), String> {
    let items = store.table(items::ITEM_TABLE).ok_or("drops: the dump has no item table, so the models are unknown")?;
    let at = items.column(items::ITEM_TABLE, "id")?;
    let models: HashSet<i64> = items.rows.iter().filter_map(|row| row[at].as_int()).collect();
    let sheets: HashSet<i64> = monsters.grade_numbers.keys().map(|(monster, _)| *monster).collect();
    let files = drops::convert(store, &models, &sheets).map_err(|errors| {
        for e in &errors {
            eprintln!("drops: {e}");
        }
        format!("drops: {} error(s), nothing written for drops", errors.len())
    })?;
    for warning in &files.warnings {
        println!("drops: {warning}");
    }
    println!(
        "drops: {} drops, {} left out for an object without a model, {} for a monster without a sheet, {} put right after the rebuild of the table",
        files.lines, files.no_model, files.no_sheet, files.corrected
    );
    if let Some(out) = out {
        write_files(out, &[("drops.txt", &files.text)])?;
        println!("drops: written to {}", out.display());
    }
    Ok(())
}

/// Writes the workshop recipes (spec 46 §10) from the job and recipe tables of the dump.
fn recipes_step(dumps: &[PathBuf], out: Option<&Path>) -> Result<(), String> {
    let store = store::load(dumps, &[recipes::JOBS_TABLE, recipes::CRAFT_TABLE])?;
    let files = recipes::convert(&store).map_err(|errors| {
        for e in &errors {
            eprintln!("recipes: {e}");
        }
        format!("recipes: {} error(s), nothing written for recipes", errors.len())
    })?;
    for warning in &files.warnings {
        println!("recipes: {warning}");
    }
    println!("recipes: {} recipes", files.recipes);
    if let Some(out) = out {
        write_files(out, &[("receitas.txt", &files.text)])?;
        println!("recipes: written to {}", out.display());
    }
    Ok(())
}

fn items_step(dumps: &[PathBuf], out: Option<&Path>) -> Result<(), String> {
    let store = store::load(dumps, &[items::ITEM_TABLE, items::SET_TABLE, items::RUNE_TABLE])?;
    let files = items::convert(&store).map_err(|errors| {
        for e in &errors {
            eprintln!("items: {e}");
        }
        format!("items: {} error(s), nothing written for items", errors.len())
    })?;
    for warning in &files.warnings {
        println!("items: {warning}");
    }
    println!("items: {} rule lines, {} sets, {} runes", files.rule_lines, files.set_lines, files.rune_lines);
    if let Some(out) = out {
        write_files(
            out,
            &[("itens-regras.txt", &files.rules), ("conjuntos.txt", &files.sets), ("runas.txt", &files.runes)],
        )?;
        println!("items: written to {}", out.display());
    }
    Ok(())
}

fn pets_step(dumps: &[PathBuf], out: Option<&Path>) -> Result<(), String> {
    let store = store::load(dumps, &[pets::PET_TABLE])?;
    let files = pets::convert(&store).map_err(|errors| {
        for e in &errors {
            eprintln!("pets: {e}");
        }
        format!("pets: {} error(s), nothing written for pets", errors.len())
    })?;
    for warning in &files.warnings {
        println!("pets: {warning}");
    }
    println!("pets: {} models", files.lines);
    if let Some(out) = out {
        write_files(out, &[("familiares.txt", &files.text)])?;
        println!("pets: written to {}", out.display());
    }
    Ok(())
}

fn houses_step(dumps: &[PathBuf], out: Option<&Path>) -> Result<(), String> {
    let store = store::load(dumps, &[houses::HOUSE_TABLE])?;
    let files = houses::convert(&store).map_err(|errors| {
        for e in &errors {
            eprintln!("houses: {e}");
        }
        format!("houses: {} error(s), nothing written for houses", errors.len())
    })?;
    for warning in &files.warnings {
        println!("houses: {warning}");
    }
    println!("houses: {} houses", files.lines);
    if let Some(out) = out {
        write_files(out, &[("casas.txt", &files.text)])?;
        println!("houses: written to {}", out.display());
    }
    Ok(())
}

fn chests_step(dumps: &[PathBuf], out: Option<&Path>) -> Result<(), String> {
    let store = store::load(dumps, &[chests::CHEST_TABLE])?;
    let files = chests::convert(&store).map_err(|errors| {
        for e in &errors {
            eprintln!("chests: {e}");
        }
        format!("chests: {} error(s), nothing written for chests", errors.len())
    })?;
    for warning in &files.warnings {
        println!("chests: {warning}");
    }
    println!("chests: {} chests", files.lines);
    if let Some(out) = out {
        write_files(out, &[("baus.txt", &files.text)])?;
        println!("chests: written to {}", out.display());
    }
    Ok(())
}

/// The twelve catalog files, the map positions and the subareas. A table that does not read is left unwritten; the others are still written.
fn catalogs_step(dumps: &[PathBuf], out: Option<&Path>) -> Result<(), String> {
    let store = store::load(dumps, catalogs::TABLES)?;
    let made = [
        ("bandidos.txt", catalogs::bandits(&store)),
        ("desafios.txt", catalogs::challenges(&store)),
        ("acoes-fim-luta.txt", catalogs::end_fights(&store)),
        ("monstros-extras.txt", catalogs::extras(&store)),
        ("morfos.txt", catalogs::morphs(&store)),
        ("grupos-heroicos.txt", catalogs::heroic(&store)),
        ("grupos-heroicos-fixos.txt", catalogs::heroic_fixed(&store)),
        ("acoes-objeto.txt", catalogs::object_actions(&store)),
        ("esquemas-luta.txt", catalogs::schemas(&store)),
        ("tutorial.txt", catalogs::tutorials(&store)),
        ("mercados.txt", catalogs::markets(&store)),
        ("anuncios-mercado.txt", catalogs::market_items(&store)),
        ("mapas-posicao.txt", catalogs::map_positions(&store)),
        ("subareas.txt", catalogs::subareas(&store)),
    ];
    let mut written = Vec::new();
    let mut errors = 0;
    for (name, result) in made {
        match result {
            Ok(file) => {
                for warning in &file.warnings {
                    println!("catalogs: {warning}");
                }
                println!("catalogs: {name} {} lines", file.lines);
                written.push((name, file.text));
            }
            Err(list) => {
                for error in &list {
                    eprintln!("catalogs: {error}");
                }
                errors += 1;
            }
        }
    }
    if let Some(out) = out {
        let files: Vec<(&str, &str)> = written.iter().map(|(name, text)| (*name, text.as_str())).collect();
        write_files(out, &files)?;
    }
    if errors == 0 {
        Ok(())
    } else {
        Err(format!("catalogs: {errors} table(s) refused, the others were still written"))
    }
}

fn paddocks_step(dumps: &[PathBuf], out: Option<&Path>) -> Result<(), String> {
    let store = store::load(dumps, &[paddocks::PADDOCK_TABLE])?;
    let files = paddocks::convert(&store).map_err(|errors| {
        for e in &errors {
            eprintln!("paddocks: {e}");
        }
        format!("paddocks: {} error(s), nothing written for paddocks", errors.len())
    })?;
    for warning in &files.warnings {
        println!("paddocks: {warning}");
    }
    println!("paddocks: {} paddocks", files.lines);
    if let Some(out) = out {
        write_files(out, &[("cercados.txt", &files.text)])?;
        println!("paddocks: written to {}", out.display());
    }
    Ok(())
}

fn groups_step(
    scripts: Option<&Path>,
    grades: &BTreeMap<(i64, i64), u8>,
    times: &BTreeMap<(i64, i64), i64>,
    out: Option<&Path>,
) -> Result<(), String> {
    let dir = scripts.ok_or("the init file of the data scripts is missing")?;
    let (mut script, warnings) = data_dir::load(dir)?;
    for warning in &warnings {
        println!("scripts: {warning}");
    }
    // the fixed group of each dungeon room (spec 50 §3) is set by the dungeon scripts when the game loads them
    let sources = dungeons::read_sources(dir)?;
    let mut notes = Vec::new();
    let injected = dungeons::inject_groups(&mut script, &sources.dungeons, &mut notes);
    for note in &notes {
        println!("groups: {note}");
    }
    println!("groups: {injected} dungeon rooms with a fixed group");
    let files = groups::convert(&script, grades, times).map_err(|errors| {
        for e in &errors {
            eprintln!("groups: {e}");
        }
        format!("groups: {} error(s), nothing written for groups", errors.len())
    })?;
    for warning in &files.warnings {
        println!("groups: {warning}");
    }
    println!("groups: {} maps, {} candidates, {} fixed groups", files.maps, files.candidates, files.fixed);
    if let Some(out) = out {
        write_files(out, &[("grupos-mapas.txt", &files.groups)])?;
        println!("groups: written to {}", out.display());
    }
    Ok(())
}

/// Writes the zaaps of the maps (spec 46 §11): the scripts give the zaap cells and the coordinates, the dump the super
/// areas.
fn zaaps_step(dumps: &[PathBuf], scripts: &Path, out: Option<&Path>) -> Result<(), String> {
    let store = store::load(dumps, &[zaaps::SUB_AREA_TABLE, zaaps::AREA_TABLE, zaaps::ZAAPI_TABLE])?;
    let (script, warnings) = data_dir::load(scripts)?;
    for warning in &warnings {
        println!("scripts: {warning}");
    }
    let files = zaaps::convert(&script, &store).map_err(|errors| {
        for e in &errors {
            eprintln!("zaaps: {e}");
        }
        format!("zaaps: {} error(s), nothing written for zaaps", errors.len())
    })?;
    for warning in &files.warnings {
        println!("zaaps: {warning}");
    }
    println!("zaaps: {} zaaps", files.zaaps);
    let (zaapi_text, zaapi) = zaaps::convert_zaapi(&store).map_err(|errors| {
        for e in &errors {
            eprintln!("zaaps: {e}");
        }
        format!("zaaps: {} error(s), nothing written for zaapi", errors.len())
    })?;
    println!("zaaps: {zaapi} zaapi");
    let (no_merchant_text, no_merchant) = zaaps::no_merchant_maps(&script);
    println!("zaaps: {no_merchant} maps that forbid merchants");
    if let Some(out) = out {
        write_files(
            out,
            &[("zaaps.txt", &files.text), ("zaapi.txt", &zaapi_text), ("mapas-sem-comerciante.txt", &no_merchant_text)],
        )?;
        println!("zaaps: written to {}", out.display());
    }
    Ok(())
}

/// Writes the dungeons (spec 50): the entrances, the door keepers and the rooms, from the scripts.
fn dungeons_step(scripts: &Path, out: Option<&Path>) -> Result<(), String> {
    let sources = dungeons::read_sources(scripts)?;
    let files = dungeons::convert(&sources.creation, &sources.npcs, &sources.dungeons).map_err(|errors| {
        for e in &errors {
            eprintln!("dungeons: {e}");
        }
        format!("dungeons: {} error(s), nothing written for dungeons", errors.len())
    })?;
    for warning in &files.warnings {
        println!("dungeons: {warning}");
    }
    println!("dungeons: {} entrances, {} rooms", files.entrances, files.rooms);
    if let Some(out) = out {
        write_files(out, &[("masmorras.txt", &files.text)])?;
        println!("dungeons: written to {}", out.display());
    }
    Ok(())
}

fn experience_step(script: &Script, out: Option<&Path>) -> Result<(), String> {
    let text = experience::render(script).map_err(|e| format!("experience: {e}"))?;
    println!("experience: {} levels", text.lines().count());
    if let Some(out) = out {
        write_files(out, &[("experiencia.txt", &text)])?;
        println!("experience: written to {}", out.display());
    }
    Ok(())
}

fn gathering_step(script: &Script, out: Option<&Path>) -> Result<(), String> {
    let tables = gathering::render(script).map_err(|e| format!("gathering: {e}"))?;
    for warning in &tables.warnings {
        println!("gathering: {warning}");
    }
    println!(
        "gathering: {} skill rows, {} job tools, {} animations, {} job levels, {} workshop objects",
        tables.skills.lines().count(),
        tables.tools.lines().count(),
        tables.animations.lines().count(),
        tables.job_xp.lines().count(),
        tables.benches.lines().count()
    );
    if let Some(out) = out {
        write_files(
            out,
            &[
                ("coleta-pericias.txt", &tables.skills),
                ("ferramentas-oficios.txt", &tables.tools),
                ("animacoes-coleta.txt", &tables.animations),
                ("experiencia-oficios.txt", &tables.job_xp),
                ("bancadas-oficios.txt", &tables.benches),
            ],
        )?;
        println!("gathering: written to {}", out.display());
    }
    Ok(())
}

fn run(options: &Options) -> Result<(), String> {
    let wants = |name: &str| options.only.iter().any(|o| o == name);
    let out = options.out.as_deref();
    let mut refused = 0;
    let mut report = |result: Result<(), String>| {
        if let Err(e) = result {
            eprintln!("{e}");
            refused += 1;
        }
    };

    if wants("spells") || wants("monsters") || wants("groups") || wants("drops") {
        // The monsters check their spell pairs against the spell table, so both tables are read for them. The groups
        // name the grades of the monsters, so the monster table is read for them too.
        let mut names = vec![spells::SPELL_TABLE];
        if wants("monsters") || wants("groups") || wants("drops") {
            names.push(monsters::MONSTER_TABLE);
        }
        if wants("drops") {
            names.push(drops::DROP_TABLE);
            names.push(items::ITEM_TABLE);
        }
        if wants("groups") {
            names.push(groups::FIX_TABLE);
        }
        let store = store::load(&options.dumps, &names)?;
        let converted = spells::convert(&store);
        let respawn = groups::respawn_times(store.table(groups::FIX_TABLE));
        if wants("spells") {
            report(spells_step(&converted, out));
        }
        let monster_files = if wants("monsters") || wants("groups") || wants("drops") {
            match monsters_step(&store, &converted, out, wants("monsters")) {
                Ok(files) => Some(files),
                Err(e) => {
                    report(Err(e));
                    None
                }
            }
        } else {
            None
        };
        if wants("drops") {
            report(match &monster_files {
                Some(files) => drops_step(&store, files, out),
                None => Err("drops: the monster table has errors, so the sheets cannot be listed".into()),
            });
        }
        if wants("groups") {
            match (monster_files, respawn) {
                (Some(files), Ok((times, notes))) => {
                    for note in &notes {
                        println!("groups: {note}");
                    }
                    report(groups_step(options.scripts.as_deref(), &files.grade_numbers, &times, out))
                }
                (Some(_), Err(e)) => report(Err(e)),
                (None, _) => {
                    report(Err("groups: the monster table has errors, so the grades cannot be numbered".into()))
                }
            }
        }
    }

    if wants("recipes") {
        report(recipes_step(&options.dumps, out));
    }
    if wants("items") {
        report(items_step(&options.dumps, out));
    }
    if wants("paddocks") {
        report(paddocks_step(&options.dumps, out));
    }
    if wants("houses") {
        report(houses_step(&options.dumps, out));
    }
    if wants("chests") {
        report(chests_step(&options.dumps, out));
    }
    if wants("catalogs") {
        report(catalogs_step(&options.dumps, out));
    }
    if wants("pets") {
        report(pets_step(&options.dumps, out));
    }
    if wants("zaaps") {
        match options.scripts.as_deref() {
            Some(scripts) => report(zaaps_step(&options.dumps, scripts, out)),
            None => report(Err("zaaps: the init file of the data scripts is missing".to_string())),
        }
    }
    if wants("dungeons") {
        match options.scripts.as_deref() {
            Some(scripts) => report(dungeons_step(scripts, out)),
            None => report(Err("dungeons: the init file of the data scripts is missing".to_string())),
        }
    }
    if wants("experience") || wants("gathering") {
        let dir = options.scripts.as_deref().ok_or("the init file of the data scripts is missing")?;
        let (script, warnings) = data_dir::load(dir)?;
        for warning in &warnings {
            println!("scripts: {warning}");
        }
        if wants("experience") {
            report(experience_step(&script, out));
        }
        if wants("gathering") {
            report(gathering_step(&script, out));
        }
    }

    if options.check {
        let store = store::load(&options.dumps, &check::tables())?;
        print!("{}", check::report(&check::counts(&store)));
    }

    if refused == 0 {
        Ok(())
    } else {
        Err(format!("{refused} table(s) refused, see above"))
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse_args(&args) {
        Ok(options) => options,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn without_a_list_every_table_whose_input_is_given_is_chosen() {
        let dumps = parse_args(&args(&["--dump", "game.sql"])).expect("parses");
        assert_eq!(
            dumps.only,
            ["spells", "monsters", "drops", "recipes", "items", "pets", "paddocks", "houses", "chests", "catalogs"]
        );
        let scripts = parse_args(&args(&["--scripts", "scripts"])).expect("parses");
        assert_eq!(scripts.only, ["experience", "gathering", "dungeons"]);
        let both = parse_args(&args(&["--dump", "game.sql", "--scripts", "scripts"])).expect("parses");
        assert_eq!(
            both.only,
            [
                "spells",
                "monsters",
                "groups",
                "experience",
                "gathering",
                "drops",
                "recipes",
                "items",
                "zaaps",
                "dungeons",
                "pets",
                "paddocks",
                "houses",
                "chests",
                "catalogs",
            ]
        );
    }

    #[test]
    fn the_check_flag_needs_a_dump() {
        assert!(parse_args(&args(&["--scripts", "s", "--check"])).is_err());
        assert!(parse_args(&args(&["--dump", "d", "--check"])).expect("parses").check);
    }

    #[test]
    fn a_table_without_its_input_is_a_usage_error() {
        assert!(parse_args(&args(&["--scripts", "s", "--only", "monsters"])).is_err());
        assert!(parse_args(&args(&["--scripts", "s", "--only", "groups"])).is_err());
        assert!(parse_args(&args(&["--dump", "d", "--only", "gathering"])).is_err());
        assert!(parse_args(&args(&["--dump", "d", "--only", "bogus"])).is_err());
        assert!(parse_args(&args(&["--scripts", "s", "--only", "recipes"])).is_err(), "recipes need a dump");
        assert!(parse_args(&args(&[])).is_err());
    }

    #[test]
    fn the_lists_and_the_folders_are_read_from_the_arguments() {
        let parsed = parse_args(&args(&["--dump", "a.sql", "--dump", "b.sql", "--out", "o", "--only", "monsters"]))
            .expect("parses");
        assert_eq!(parsed.dumps.len(), 2);
        assert_eq!(parsed.out.as_deref(), Some(Path::new("o")));
        assert_eq!(parsed.only, ["monsters"]);
    }
}
