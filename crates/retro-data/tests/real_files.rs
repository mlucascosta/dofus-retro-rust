//! Tests against the real game files. They only run with the environment variable pointing at the folder;
//! without it, each test says so and passes without doing anything. No real data stays in the repository.
//!
//!   DOFUS_RETRO_CLIENTE  client folder (the one with data/maps)
//!   DOFUS_RETRO_IDIOMA   folder with versions_<language>.txt and swf/ (default: <client>/data/lang)
//!   DOFUS_RETRO_SERVER_DATA      server scripts/data folder (maps/ and notloaded/), to check the decryption

use retro_data::lang::{read_versions, LangFile};
use retro_data::map::MapFile;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn folder(var: &str) -> Option<PathBuf> {
    let p = std::env::var_os(var).map(PathBuf::from);
    if p.is_none() {
        eprintln!("{var} not set: real-file test skipped");
    }
    p
}

fn map_files(client: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(client.join("data/maps"))
        .expect("data/maps")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "swf"))
        .collect();
    v.sort();
    v
}

#[test]
fn all_maps_open() {
    let Some(client) = folder("DOFUS_RETRO_CLIENTE") else { return };
    let files = map_files(&client);
    assert!(!files.is_empty());
    let mut failures = Vec::new();
    for p in &files {
        match MapFile::open(p) {
            Ok(m) => {
                let name = p.file_name().unwrap().to_string_lossy();
                assert!(name.starts_with(&format!("{}_", m.id)), "{name}: id {}", m.id);
                assert!(m.encrypted_data.len() % 2 == 0 && m.encrypted_data.bytes().all(|b| b.is_ascii_hexdigit()));
            }
            Err(e) => failures.push(format!("{}: {e}", p.display())),
        }
    }
    eprintln!("maps read: {} of {}", files.len() - failures.len(), files.len());
    assert!(failures.is_empty(), "{:?}", &failures[..failures.len().min(10)]);
}

/// Reads the keys of MapDef(id, "data", "key", ...) in the Lua scripts, without regex.
fn lua_keys(root: &Path) -> HashMap<(u32, String), String> {
    let mut out = HashMap::new();
    let mut stack = vec![root.join("maps"), root.join("notloaded")];
    while let Some(d) = stack.pop() {
        let Ok(it) = std::fs::read_dir(&d) else { continue };
        for e in it.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "lua") {
                let Ok(t) = std::fs::read(&p) else { continue };
                let t = String::from_utf8_lossy(&t[..t.len().min(6000)]).into_owned();
                let Some(i) = t.find("MapDef(") else { continue };
                let fields: Vec<&str> = t[i + 7..].splitn(4, ',').map(|s| s.trim().trim_matches('"')).collect();
                if fields.len() == 4 {
                    if let Ok(id) = fields[0].parse() {
                        out.insert((id, fields[1].to_owned()), fields[2].to_owned());
                    }
                }
            }
        }
    }
    out
}

#[test]
fn maps_decrypt_with_server_keys() {
    let (Some(client), Some(lua)) = (folder("DOFUS_RETRO_CLIENTE"), folder("DOFUS_RETRO_SERVER_DATA")) else { return };
    let keys = lua_keys(&lua);
    let (mut with_key, mut ok, mut cells) = (0, 0, 0usize);
    for p in map_files(&client) {
        let name = p.file_stem().unwrap().to_string_lossy().trim_end_matches('X').to_owned();
        let Some((id, data)) = name.split_once('_') else { continue };
        let Some(key) = keys.get(&(id.parse().unwrap_or(0), data.to_owned())) else { continue };
        with_key += 1;
        let m = MapFile::open(&p).unwrap();
        if let Ok(c) = m.cells(key) {
            ok += 1;
            cells += c.len();
        }
    }
    eprintln!("maps with a key in Lua: {with_key}; decrypted: {ok}; cells: {cells}");
    assert!(with_key > 0);
    assert!(ok * 100 >= with_key * 99, "decrypted only {ok} of {with_key}");
}

#[test]
fn latest_lang_opens() {
    let lang = match std::env::var_os("DOFUS_RETRO_IDIOMA") {
        Some(p) => PathBuf::from(p),
        None => match folder("DOFUS_RETRO_CLIENTE") {
            Some(c) => c.join("data/lang"),
            None => return,
        },
    };
    let Ok(text) = std::fs::read_to_string(lang.join("versions_pt.txt")) else {
        eprintln!("no versions_pt.txt in {}: skipped", lang.display());
        return;
    };
    let versions = read_versions(&text);
    assert!(versions.len() > 30, "{} kinds", versions.len());
    let mut opened = 0;
    for v in &versions {
        let path = lang.join("swf").join(v.file_name());
        if !path.exists() {
            continue;
        }
        let a = LangFile::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(a.data().count() > 0, "{} without data", v.file_name());
        opened += 1;
    }
    eprintln!("lang files opened: {opened} of {}", versions.len());
    assert!(opened > 30);
}
