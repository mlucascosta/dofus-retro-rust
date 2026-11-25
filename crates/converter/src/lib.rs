//! Converters from SWF to the target formats (`retro_data::destination`). They run on the author's machine, reading
//! the original game folder, and write into a data folder outside the repository.

use retro_data::destination::{lang_to_json, PlainMap};
use retro_data::lang::{read_versions, LangFile};
use retro_data::map::MapFile;
use retro_data::DataError;
use std::collections::HashMap;
use std::path::Path;

pub mod texts;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Summary {
    pub converted: usize,
    pub missing: Vec<String>,
}

/// Lang: for each `versions_<language>.txt`, converts the current version of each kind into
/// `<out>/idioma/<kind>_<language>.json`.
pub fn convert_lang(folder: &Path, out: &Path) -> Result<Summary, DataError> {
    let destination = out.join("idioma");
    std::fs::create_dir_all(&destination)?;
    let mut r = Summary::default();
    let mut versions: Vec<_> = std::fs::read_dir(folder)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("versions_")))
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    versions.sort();
    for v in versions {
        for item in read_versions(&std::fs::read_to_string(&v)?) {
            let origin = folder.join("swf").join(item.file_name());
            match LangFile::open(&origin) {
                Ok(a) => {
                    std::fs::write(
                        destination.join(format!("{}_{}.json", item.kind, item.language)),
                        lang_to_json(&a),
                    )?;
                    r.converted += 1;
                }
                Err(e) => r.missing.push(format!("{}: {e}", item.file_name())),
            }
        }
    }
    Ok(r)
}

/// Map keys in the server Lua scripts (`MapDef(id, "data", "key",...)`), by (id, date).
pub fn lua_keys(root: &Path) -> HashMap<(u32, String), String> {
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
                let c: Vec<&str> = t[i + 7..].splitn(4, ',').map(|s| s.trim().trim_matches('"')).collect();
                if let (4, Ok(id)) = (c.len(), c[0].parse()) {
                    out.insert((id, c[1].to_owned()), c[2].to_owned());
                }
            }
        }
    }
    out
}

/// Maps: decrypts each `<id>_<date>X.swf` with the server key and writes `<out>/mapas/<id>_<date>.txt`.
/// Maps without a key (or with a wrong key) go to `missing`; for those, use the statistical recovery of the decryption
/// tool and bring the result in with [`import_plain_maps`].
pub fn convert_maps(maps_dir: &Path, lua: &Path, out: &Path) -> Result<Summary, DataError> {
    let destination = out.join("mapas");
    std::fs::create_dir_all(&destination)?;
    let keys = lua_keys(lua);
    let mut r = Summary::default();
    let mut files: Vec<_> = std::fs::read_dir(maps_dir)?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    files.sort();
    for p in files.into_iter().filter(|p| p.extension().is_some_and(|x| x == "swf")) {
        let name = p.file_stem().unwrap_or_default().to_string_lossy().trim_end_matches('X').to_owned();
        let Some((id, data)) = name.split_once('_') else { continue };
        let converted = keys
            .get(&(id.parse().unwrap_or(0), data.to_owned()))
            .ok_or(DataError::EmptyKey)
            .and_then(|k| PlainMap::from_file(&MapFile::open(&p)?, k));
        match converted {
            Ok(m) => {
                std::fs::write(destination.join(format!("{name}.txt")), m.write())?;
                r.converted += 1;
            }
            Err(e) => r.missing.push(format!("{name}: {e}")),
        }
    }
    Ok(r)
}

/// Brings in already-plain maps (for example from the decryption tool's `mapas-decifrados/`), checking each one.
pub fn import_plain_maps(folder: &Path, out: &Path) -> Result<Summary, DataError> {
    let destination = out.join("mapas");
    std::fs::create_dir_all(&destination)?;
    let mut r = Summary::default();
    for e in std::fs::read_dir(folder)?.flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "txt")
            || p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('_'))
        {
            continue;
        }
        let target = destination.join(p.file_name().unwrap_or_default());
        if target.exists() {
            continue;
        }
        match std::fs::read(&p)
            .map_err(DataError::from)
            .and_then(|b| PlainMap::read(&b.iter().map(|&c| char::from(c)).collect::<String>()))
        {
            Ok(m) => {
                std::fs::write(target, m.write())?;
                r.converted += 1;
            }
            Err(e) => r.missing.push(format!("{}: {e}", p.display())),
        }
    }
    Ok(r)
}

/// Where a client file ends up in the data pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub id: String,
    pub kind: &'static str,
    /// Path in the data pack (sheet folder, text file or JSON).
    pub path: String,
    /// One of `retro_data::pack::FAMILIES`.
    pub family: &'static str,
}

const ICONS: [&str; 8] = ["challenges", "jobs", "alignments", "smileys", "emotes", "gifts", "extra", "auras"];
const PROGRAM: [&str; 4] = ["loader", "preloader", "modules/core", "modules/soma"];

/// Destination of each client `.swf` (same rule as `destino_de` in the decryption converters). Lang and audio have
/// no per-file destination: they come in through the lang JSON files and the sound index.
pub fn swf_destination(rel: &str) -> Option<Destination> {
    let without = rel.strip_suffix(".swf")?;
    let p: Vec<&str> = without.split('/').collect();
    let rest = p.get(2..).map(|r| r.join("/")).unwrap_or_default();
    let d = |id: String, kind, path: String, family| Some(Destination { id, kind, path, family });
    match p.as_slice() {
        ["data", "maps", name] => {
            let n = name.trim_end_matches('X');
            d(format!("mapa/{n}"), "mapa", format!("mapas/{n}.txt"), "mapas")
        }
        ["data", "lang", ..] | ["audio", ..] => None,
        ["clips", "sprites", ..] => d(format!("figura/{rest}"), "figura", format!("figuras/{rest}"), "figuras"),
        ["clips", "items", ..] => d(format!("item/{rest}"), "item", format!("itens/{rest}"), "itens"),
        ["clips", "spells", ..] => d(format!("feitico/{rest}"), "feitico", format!("feiticos/{rest}"), "feiticos"),
        ["clips", "artworks", sub, ..] => d(
            format!("ilustracao/{rest}"),
            "ilustracao",
            format!("ilustracoes/{rest}"),
            if *sub == "big" { "ilustracoes_big" } else { "ilustracoes_outras" },
        ),
        ["clips", "gfx", ..] => d(
            format!("grafico_de_mapa/{rest}"),
            "grafico_de_mapa",
            format!("graficos-de-mapa/{rest}"),
            "graficos_de_mapa",
        ),
        ["clips", "maps", ..] => d(
            format!("grafico_de_mapa/fundos/{rest}"),
            "grafico_de_mapa",
            format!("graficos-de-mapa/fundos/{rest}"),
            "graficos_de_mapa",
        ),
        ["data", "docs", name] => {
            d(format!("documento/{name}"), "documento", format!("documentos/{name}.json"), "documentos")
        }
        ["data", "tutorials", name] => {
            d(format!("tutorial/{name}"), "tutorial", format!("tutoriais/{name}.json"), "tutoriais")
        }
        _ if PROGRAM.contains(&without) => {
            let n = p.last().copied().unwrap_or_default();
            d(format!("programa/{n}"), "interface", format!("interface/programa/{n}"), "programa")
        }
        _ => {
            let family = match p.as_slice() {
                ["clips", _] => "clips_soltos",
                ["clips", "emblems", ..] => "emblemas",
                ["clips", "cinematics", ..] => "cinematicas",
                ["clips", folder, ..] if ICONS.contains(folder) => "icones",
                ["data", "docs", ..] => "documentos",
                _ => "outros",
            };
            d(format!("interface/{without}"), "interface", format!("interface/{without}"), family)
        }
    }
}

/// Last record of each job in the converters' `<pack>/_conversao/*.jsonl` files: id → failure reason (only the ones
/// whose last run failed).
pub fn recorded_failures(pack: &Path) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Ok(dir) = std::fs::read_dir(pack.join("_conversao")) else { return out };
    let mut files: Vec<_> =
        dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).collect();
    files.sort();
    for a in files {
        let Ok(t) = std::fs::read_to_string(&a) else { continue };
        for line in t.lines() {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            let id = v.get("id").and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
            if v.get("estado").and_then(serde_json::Value::as_str) == Some("falhou") {
                let m = v.get("motivo").and_then(serde_json::Value::as_str).unwrap_or("falhou").to_owned();
                out.insert(id, m);
            } else {
                out.remove(&id);
            }
        }
    }
    out
}

fn exists(pack: &Path, path: &str) -> bool {
    let p = pack.join(path);
    if p.is_dir() {
        std::fs::read_dir(&p).map(|mut d| d.next().is_some()).unwrap_or(false)
    } else {
        p.is_file()
    }
}

struct Lines<'a> {
    pack: &'a Path,
    failures: HashMap<String, String>,
    lines: Vec<String>,
}

impl Lines<'_> {
    fn input(&mut self, id: &str, kind: &str, path: &str, origin: &str, family: &str, extra: &str) {
        let q = |s: &str| serde_json::Value::String(s.to_owned()).to_string();
        let state = if exists(self.pack, path) {
            "\"estado\": \"convertido\"".to_owned()
        } else if let Some(m) = self.failures.get(id) {
            format!("\"estado\": \"falhou\", \"motivo\": {}", q(m))
        } else {
            "\"estado\": \"pendente\"".to_owned()
        };
        self.lines.push(format!(
            "  {{\"id\": {}, \"tipo\": {}, \"caminho\": {}, \"origem\": {}, \"familia\": {}, {state}{extra}}}",
            q(id),
            q(kind),
            q(path),
            q(origin),
            q(family)
        ));
    }
}

/// Writes `pacote.json`: one entry for each client SWF, each converted lang file and each sound (from the index
/// `sons/sons.json` if the sounds were already extracted; otherwise from the `audio` lang lists). Each entry is
/// `convertido` if the destination exists, `falhou` if the converter record says it failed, otherwise `pendente`.
pub fn build_index(client: &Path, pack: &Path, language: &str) -> Result<Summary, DataError> {
    let mut l = Lines { pack, failures: recorded_failures(pack), lines: Vec::new() };
    let mut stack = vec![client.to_owned()];
    let mut files = Vec::new();
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "swf") {
                files.push(p.strip_prefix(client).unwrap_or(&p).to_string_lossy().replace('\\', "/"));
            }
        }
    }
    files.sort();
    for rel in &files {
        if let Some(d) = swf_destination(rel) {
            l.input(&d.id, d.kind, &d.path, rel, d.family, "");
        }
    }
    if let Ok(dir) = std::fs::read_dir(pack.join("idioma")) {
        let mut names: Vec<String> = dir.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        for n in names.iter().filter(|n| n.ends_with(".json")) {
            let id = n.trim_end_matches(".json");
            l.input(&format!("idioma/{id}"), "idioma", &format!("idioma/{n}"), "lang", "idioma", "");
        }
    }
    let mut notices = Vec::new();
    let sound_index = pack.join("sons").join("sons.json");
    if let Ok(t) = std::fs::read_to_string(&sound_index) {
        let sounds = retro_data::sound::SoundIndex::read(&t)?;
        for s in &sounds.sounds {
            let (kind, origin, family) = match s.kind {
                retro_data::sound::SoundKind::Music => ("musica", "audio/musics.swf", "musicas"),
                retro_data::sound::SoundKind::Effect => ("efeito_sonoro", "audio/effects.swf", "efeitos_sonoros"),
            };
            let extra = format!(", \"laco\": {}, \"volume\": {}", s.looped, s.volume);
            let path = s.file.clone().unwrap_or_else(|| format!("sons/sem-arquivo/{}", s.name));
            l.input(&s.id, kind, &path, origin, family, &extra);
        }
    } else {
        lang_sounds(&mut l, pack, language, &mut notices);
    }
    let converted = l.lines.iter().filter(|x| x.contains("\"convertido\"")).count();
    let text = format!(
        "{{\"formato\": \"{}\", \"versao_do_jogo\": \"1.39.8\", \"gerado_em\": \"\",\n \"recursos\": [\n{}\n ]}}\n",
        retro_data::pack::FORMAT,
        l.lines.join(",\n")
    );
    std::fs::create_dir_all(pack)?;
    std::fs::write(pack.join(retro_data::pack::INDEX_NAME), text)?;
    let mut missing: Vec<String> =
        l.lines.iter().filter(|x| !x.contains("\"convertido\"")).map(|x| x.trim().to_owned()).collect();
    missing.extend(notices);
    Ok(Summary { converted, missing })
}

/// Sounds from the `audio` lang lists (before the sounds are extracted).
fn lang_sounds(l: &mut Lines, pack: &Path, language: &str, notices: &mut Vec<String>) {
    let audio = pack.join("idioma").join(format!("audio_{language}.json"));
    let Ok(a) = std::fs::read_to_string(&audio)
        .map_err(DataError::from)
        .and_then(|t| retro_data::destination::lang_from_json(&t))
    else {
        notices.push(texts::no_audio_lang(&audio.display().to_string()));
        return;
    };
    for (var, kind, folder, origin, family) in [
        ("AUM", "musica", "sons/musicas", "audio/musics.swf", "musicas"),
        ("AUE", "efeito_sonoro", "sons/efeitos", "audio/effects.swf", "efeitos_sonoros"),
    ] {
        let Some(items) = a.get(var) else { continue };
        let pairs: Vec<(String, &retro_data::AvmValue)> = match items {
            retro_data::AvmValue::Object(o) => o.iter().map(|(k, v)| (k.clone(), v)).collect(),
            retro_data::AvmValue::List(l) => {
                l.iter().enumerate().filter(|(_, v)| v.field("f").is_some()).map(|(i, v)| (i.to_string(), v)).collect()
            }
            _ => vec![],
        };
        for (id, v) in pairs {
            let Some(f) = v.field("f").and_then(retro_data::AvmValue::as_text) else { continue };
            let looped = v.field("l").and_then(retro_data::AvmValue::as_bool).unwrap_or(false);
            let vol = v.field("v").and_then(retro_data::AvmValue::as_int).unwrap_or(100);
            let extra = format!(", \"laco\": {looped}, \"volume\": {vol}");
            l.input(&format!("{kind}/{id}"), kind, &format!("{folder}/{f}"), origin, family, &extra);
        }
    }
}

/// Documents and tutorials (`data/docs/*.swf`, `data/tutorials/*.swf`): each file's code only builds fields (title,
/// pages, tutorial actions); it becomes `documento-1` JSON (same layout as the lang).
pub fn convert_docs(client: &Path, out: &Path) -> Result<Summary, DataError> {
    let mut r = Summary::default();
    for (folder, destination) in [("data/docs", "documentos"), ("data/tutorials", "tutoriais")] {
        let Ok(dir) = std::fs::read_dir(client.join(folder)) else { continue };
        let target = out.join(destination);
        std::fs::create_dir_all(&target)?;
        let mut files: Vec<_> =
            dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "swf")).collect();
        files.sort();
        for p in files {
            let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let converted = std::fs::read(&p)
                .map_err(DataError::from)
                .and_then(|b| retro_data::avm1::file_variables(&retro_data::swf::SwfFile::read(&b)?));
            match converted {
                Ok(v) => {
                    let json = retro_data::destination::lang_to_json(&retro_data::lang::LangFile { variables: v })
                        .replacen("idioma-1", "documento-1", 1);
                    std::fs::write(target.join(format!("{name}.json")), json)?;
                    r.converted += 1;
                }
                Err(e) => r.missing.push(format!("{folder}/{name}.swf: {e}")),
            }
        }
    }
    Ok(r)
}

/// Completeness table per family, read from the index.
pub fn completeness_table(pack: &Path) -> Result<String, DataError> {
    let p = retro_data::pack::DataPack::open(pack)?;
    let mut s = format!(
        "{:<20} {:>8} {:>11} {:>7} {:>9} {:>6}\n",
        texts::TABLE_HEADER[0],
        texts::TABLE_HEADER[1],
        texts::TABLE_HEADER[2],
        texts::TABLE_HEADER[3],
        texts::TABLE_HEADER[4],
        texts::TABLE_HEADER[5]
    );
    let (mut t, mut c, mut f) = (0, 0, 0);
    for (fam, total, ok, failures) in p.completeness() {
        if total == 0 && !retro_data::pack::FAMILIES.contains(&fam.as_str()) {
            continue;
        }
        let pct = if total == 0 { 0.0 } else { ok as f64 * 100.0 / total as f64 };
        s.push_str(&format!(
            "{:<20} {:>8} {:>11} {:>7} {:>9} {:>5.1}%\n",
            fam,
            total,
            ok,
            failures,
            total - ok - failures,
            pct
        ));
        (t, c, f) = (t + total, c + ok, f + failures);
    }
    let pct = if t == 0 { 0.0 } else { c as f64 * 100.0 / t as f64 };
    s.push_str(&format!("{:<20} {:>8} {:>11} {:>7} {:>9} {:>5.1}%\n", texts::TABLE_TOTAL, t, c, f, t - c - f, pct));
    Ok(s)
}
