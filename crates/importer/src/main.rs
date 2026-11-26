//! `retro-importer`: reads MySQL dumps of the server's own data, in order, and writes the lab's data tables.
//!
//! Without `--out` it only checks: it reads the dump and reports what it would write. A table with any error is not
//! written, and the errors are printed.

use importer::{spells, store};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: retro-importer --dump FILE [--dump FILE ...] [--out DIR] [--only spells]";

#[derive(Debug, Default)]
struct Options {
    dumps: Vec<PathBuf>,
    out: Option<PathBuf>,
    only: Vec<String>,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = |flag: &str| rest.next().cloned().ok_or_else(|| format!("{flag} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--dump" => options.dumps.push(PathBuf::from(value("--dump")?)),
            "--out" => options.out = Some(PathBuf::from(value("--out")?)),
            "--only" => options.only.extend(value("--only")?.split(',').map(|s| s.trim().to_string())),
            other => return Err(format!("unknown argument {other}\n{USAGE}")),
        }
    }
    if options.dumps.is_empty() {
        return Err(format!("no dump given\n{USAGE}"));
    }
    if options.only.is_empty() {
        options.only.push("spells".to_string());
    }
    for name in &options.only {
        if name != "spells" {
            return Err(format!("table {name} is not supported yet"));
        }
    }
    Ok(options)
}

fn write_spells(dir: &Path, files: &spells::SpellFiles) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let outputs = [
        ("feiticos.txt", &files.feiticos),
        ("feiticos-criticos.txt", &files.criticos),
        ("feiticos-alvos.txt", &files.alvos),
        ("feiticos-tipos.txt", &files.tipos),
        // The server reads this file too. No class-to-spell table is in the dump (spec 46, P-S2), so it is empty.
        ("feiticos-classe.txt", &String::new()),
    ];
    for (name, text) in outputs {
        let path = dir.join(name);
        fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn run(options: &Options) -> Result<(), String> {
    for name in &options.only {
        match name.as_str() {
            "spells" => {
                let store = store::load(&options.dumps, &[spells::SPELL_TABLE])?;
                let files = match spells::convert(&store) {
                    Ok(files) => files,
                    Err(errors) => {
                        for e in &errors {
                            eprintln!("spells: {e}");
                        }
                        return Err(format!("spells: {} error(s), nothing written for spells", errors.len()));
                    }
                };
                for skipped in &files.skipped {
                    println!("spells: left out (pending, spec 46 P-S6): {skipped}");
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
                if let Some(out) = &options.out {
                    write_spells(out, &files)?;
                    println!("spells: written to {}", out.display());
                }
            }
            other => return Err(format!("table {other} is not supported yet")),
        }
    }
    Ok(())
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
