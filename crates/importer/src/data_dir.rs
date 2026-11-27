//! Loads the game's data scripts from their folder, in the order the folder's init file gives (spec 46 §6.12).
//!
//! The init file names the files to load with one call each: a single file (read once) or a folder (every `.lua` file
//! of it, by file name). The calls of the init file are read first, then the loads are read in the order they appear
//! in that file. Nothing is run: the reader of [`crate::scripts`] keeps the values and the calls.

use std::path::Path;

use crate::scripts::{Script, Value};

/// The init file of the tests.
#[cfg(test)]
const INIT_FILE: &str = "Init.lua";

/// The call that loads one file of the folder.
const FILE_CALL: &str = "requireReload";
/// The call that loads every file of a folder.
const FOLDER_CALL: &str = "loadPack";

/// The loaded script, and the commands that the reader skipped, as `file line n: message`.
/// `init_path` is the init file of the data scripts, given on the command line; the paths it loads are relative to its
/// folder.
pub fn load(init_path: &Path) -> Result<(Script, Vec<String>), String> {
    let dir = init_path.parent().unwrap_or(Path::new("."));
    let mut script = Script::new();
    let mut warnings = Vec::new();

    let init = read(init_path)?;
    let skipped = script.run(&init).map_err(|e| format!("{}: line {}: {}", init_path.display(), e.line, e.message))?;
    let init_name = init_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    warnings.extend(skipped.iter().map(|s| format!("{init_name}: line {}: {}", s.line, s.message)));

    // The loads, in the order of the init file. Each one is a call whose first argument is a path relative to the folder.
    let mut loads: Vec<(usize, &str, String)> = Vec::new();
    for name in [FILE_CALL, FOLDER_CALL] {
        for call in script.calls(name) {
            let path = call
                .args
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| format!("{init_name}: line {}: {name} needs a path", call.line))?;
            loads.push((call.line, name, path.to_string()));
        }
    }
    loads.sort();

    for (_, name, relative) in loads {
        let target = dir.join(&relative);
        let files = if name == FOLDER_CALL { lua_files(&target)? } else { vec![target.with_extension("lua")] };
        for file in files {
            let source = read(&file)?;
            let skipped =
                script.run(&source).map_err(|e| format!("{}: line {}: {}", file.display(), e.line, e.message))?;
            let shown = file.strip_prefix(dir).unwrap_or(&file).display().to_string();
            warnings.extend(skipped.iter().map(|s| format!("{shown}: line {}: {}", s.line, s.message)));
        }
    }
    Ok((script, warnings))
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The `.lua` files of a folder and of all its subfolders, sorted by path. The game walks the folder and its subfolders
/// in the order the file system gives; the sort only fixes that order here.
pub fn lua_files(folder: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut files = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "lua") {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("importer-data-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in files {
            let full = dir.join(path);
            std::fs::create_dir_all(full.parent().expect("has a parent")).expect("creates the folder");
            std::fs::write(&full, text).expect("writes the file");
        }
        dir
    }

    #[test]
    fn loads_follow_the_init_file_and_a_folder_is_read_by_name() {
        let dir = folder(
            "order",
            &[
                (INIT_FILE, "requireReload(\"data/One\")\nloadPack(\"packs\")\nrequireReload(\"data/Two\")\n"),
                ("data/One.lua", "A = 1\n"),
                ("data/Two.lua", "B = A\n"),
                ("packs/b.lua", "C = 2\n"),
                ("packs/a.lua", "D = 3\n"),
            ],
        );
        let (script, warnings) = load(&dir.join(INIT_FILE)).expect("loads");
        assert_eq!(script.global("A").and_then(Value::as_int), Some(1));
        assert_eq!(script.global("B").and_then(Value::as_int), Some(1));
        assert_eq!(script.global("C").and_then(Value::as_int), Some(2));
        assert_eq!(script.global("D").and_then(Value::as_int), Some(3));
        assert!(warnings.is_empty(), "{warnings:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_is_read_with_its_subfolders() {
        let dir = folder(
            "subfolders",
            &[
                (INIT_FILE, "loadPack(\"packs\")\n"),
                ("packs/top.lua", "A = 1\n"),
                ("packs/unsorted/deep.lua", "B = 2\n"),
                ("packs/unsorted/notes.txt", "C = 3\n"),
            ],
        );
        let (script, warnings) = load(&dir.join(INIT_FILE)).expect("loads");
        assert_eq!(script.global("A").and_then(Value::as_int), Some(1));
        assert_eq!(script.global("B").and_then(Value::as_int), Some(2));
        assert!(script.global("C").is_none(), "only .lua files are read");
        assert!(warnings.is_empty(), "{warnings:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_file_is_refused_with_its_path() {
        let dir = folder("missing", &[(INIT_FILE, "requireReload(\"data/Gone\")\n")]);
        let err = load(&dir.join(INIT_FILE)).expect_err("the file is not there");
        assert!(err.contains("Gone.lua"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_init_file_without_a_path_is_refused() {
        let dir = folder("nopath", &[(INIT_FILE, "requireReload(3)\n")]);
        assert!(load(&dir.join(INIT_FILE)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
