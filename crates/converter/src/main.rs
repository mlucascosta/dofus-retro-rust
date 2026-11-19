//! retro-converter: converts data SWF files into the target formats, in a folder outside the repository.
use converter::texts;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let a: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let cmd = a.first().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let r = match (cmd.as_str(), a.len()) {
        ("lang" | "idioma", 3) => converter::convert_lang(&a[1], &a[2]),
        ("maps" | "mapas", 4) => converter::convert_maps(&a[1], &a[2], &a[3]),
        ("import-maps" | "importar-mapas", 3) => converter::import_plain_maps(&a[1], &a[2]),
        ("docs" | "documentos", 3) => converter::convert_docs(&a[1], &a[2]),
        ("completeness" | "completude", 2) => {
            return match converter::completeness_table(&a[1]) {
                Ok(t) => {
                    print!("{t}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{}", texts::error(&e));
                    ExitCode::from(1)
                }
            }
        }
        ("index" | "indice", 3) => converter::build_index(&a[1], &a[2], "pt"),
        ("index" | "indice", 4) => converter::build_index(&a[1], &a[2], &a[3].to_string_lossy()),
        _ => {
            eprintln!("{}", texts::HELP);
            return ExitCode::from(2);
        }
    };
    match r {
        Ok(r) => {
            println!("{}", texts::summary(r.converted, r.missing.len()));
            for f in r.missing.iter().take(20) {
                println!("{}", texts::missing_item(f));
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", texts::error(&e));
            ExitCode::from(1)
        }
    }
}
