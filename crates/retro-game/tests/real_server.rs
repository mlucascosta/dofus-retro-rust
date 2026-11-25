//! Path, sight and zones against the reference server, on real maps (C11, C12). Only runs with both variables:
//!
//! - `DOFUS_RETRO_SERVER_DATA`: server `scripts/data` folder (maps with keys);
//! - `DOFUS_RETRO_RIG`: exchange folder with the external tools harness (`ferramentas/arnes-servidor`).
//!
//! First pass: writes `perguntas.txt` and stops. The harness (Java, against `the server`) reads the queries and writes
//! `respostas.txt`. Second pass: compares each reply with ours. Nothing from the maps stays in the repository.

use retro_data::map::{decrypt, read_cells};
use retro_game::grid::Grid;
use retro_game::pathfinding::{check, compress, find_path, PathCheck, PathOptions};
use retro_game::sight::{line_of_sight, zone, ZoneShape};
use retro_protocol::ids::CellId;
use retro_protocol::path::{Direction, MovePath, Step};
use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}

struct ServerMap {
    id: u32,
    width: u32,
    height: u32,
    key: String,
    data: String,
}

/// Reads the first arguments of the map definition of a server script (id, date, key, cells, width, height).
fn read_script(text: &str) -> Option<ServerMap> {
    let ini = text.find("MapDef(")? + "MapDef(".len();
    let end = ini + text[ini..].find(')')?;
    let args: Vec<String> = text[ini..end].split(',').map(|a| a.trim().trim_matches('"').to_owned()).collect();
    Some(ServerMap {
        id: args.first()?.parse().ok()?,
        key: args.get(2)?.clone(),
        data: args.get(3)?.clone(),
        width: args.get(4)?.parse().ok()?,
        height: args.get(5)?.parse().ok()?,
    })
}

fn scripts(p: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(p) else { return };
    let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    v.sort();
    for x in v {
        if x.is_dir() {
            scripts(&x, out);
        } else if x.extension().is_some_and(|e| e == "lua") {
            out.push(x);
        }
    }
}

enum Query {
    Map,
    Path { grid: usize, start: i32, path: MovePath, ours: PathCheck, from_search: bool },
    Sight { ours: bool },
    Zone { ours: Vec<i32> },
    Dist { ours: i32 },
}

#[test]
fn path_sight_and_zone_match_server() {
    let (Some(lua), Some(change)) = (std::env::var_os("DOFUS_RETRO_SERVER_DATA"), std::env::var_os("DOFUS_RETRO_RIG")) else {
        eprintln!("DOFUS_RETRO_SERVER_DATA or DOFUS_RETRO_RIG not set: skipped");
        return;
    };
    let change = PathBuf::from(change);
    let mut files = Vec::new();
    scripts(&PathBuf::from(lua).join("maps"), &mut files);
    let mut rng = Rng(0x5eed);
    let mut grids: Vec<Grid> = Vec::new();
    let mut text = String::new();
    let mut queries: Vec<Query> = Vec::new();
    let map_count = 150;
    let step = (files.len() / map_count).max(1);
    for file in files.iter().step_by(step).take(map_count) {
        let Some(m) = std::fs::read_to_string(file).ok().and_then(|t| read_script(&t)) else { continue };
        // some scripts already have the cells in plain text
        let plain = decrypt(&m.data, &m.key).unwrap_or_else(|_| m.data.clone());
        let Ok(cells) = read_cells(&plain) else { continue };
        let g = Grid::from_cells(m.width, m.height, &cells);
        let gi = grids.len();
        writeln!(text, "MAPA {} {} {} {} {}", m.id, m.width, m.height, m.key, m.data).unwrap();
        queries.push(Query::Map);
        let walkable: Vec<i32> = (0..g.count() as i32).filter(|&c| g.walkable(c, false) && !g.on_edge(c)).collect();
        if walkable.len() < 2 {
            grids.push(g);
            continue;
        }
        let all = g.count();
        // search paths: 17 pairs per map
        for _ in 0..17 {
            let (a, b) = (walkable[rng.next(walkable.len())], walkable[rng.next(walkable.len())]);
            if a == b {
                continue;
            }
            let Some(cell) = find_path(&g, a, b, &PathOptions::default()) else { continue };
            let path = compress(&g, a, &cell, false).expect("compression");
            let ours = check(&g, a, &path, &HashSet::new());
            assert!(
                matches!(ours, PathCheck::Accepted { steps, .. } if steps == cell.len()),
                "map {}: our own check refused {a}->{b}",
                m.id
            );
            writeln!(text, "CAMINHO {} {a} {path}", m.id).unwrap();
            queries.push(Query::Path { grid: gi, start: a, path, ours, from_search: true });
        }
        // random paths (straight, sometimes wrong): they exercise the check rule
        for _ in 0..10 {
            let a = walkable[rng.next(walkable.len())];
            let mut steps = Vec::new();
            let mut current = a;
            for _ in 0..1 + rng.next(3) {
                let d = rng.next(8) as u8;
                let n = 1 + rng.next(6);
                let mut c = current;
                for _ in 0..n {
                    let v = g.neighbor(c, d, false);
                    if v < 0 || v as usize >= all {
                        break;
                    }
                    c = v;
                }
                if c == current {
                    continue;
                }
                steps.push(Step { direction: Direction::new(d).unwrap(), cell: CellId(c as u16) });
                current = c;
            }
            if steps.is_empty() {
                continue;
            }
            let path = MovePath(steps);
            let ours = check(&g, a, &path, &HashSet::new());
            writeln!(text, "CAMINHO {} {a} {path}", m.id).unwrap();
            queries.push(Query::Path { grid: gi, start: a, path, ours, from_search: false });
        }
        for _ in 0..17 {
            let (a, b) = (rng.next(all) as i32, rng.next(all) as i32);
            writeln!(text, "VISAO {} {a} {b}", m.id).unwrap();
            queries.push(Query::Sight { ours: line_of_sight(&g, a, b) });
            writeln!(text, "DIST {} {a} {b}", m.id).unwrap();
            queries.push(Query::Dist { ours: g.distance(a, b) });
        }
        for _ in 0..8 {
            let (target, origin) = (rng.next(all) as i32, rng.next(all) as i32);
            let letter = ['C', 'X', 'L', 'P'][rng.next(4)];
            let size = rng.next(5) as u32;
            writeln!(text, "ZONA {} {target} {origin} {letter} {size}", m.id).unwrap();
            let mut z = zone(&g, target, origin, ZoneShape::from_letter(letter), size);
            z.sort_unstable();
            queries.push(Query::Zone { ours: z });
        }
        grids.push(g);
    }
    std::fs::create_dir_all(&change).unwrap();
    let file_p = change.join("perguntas.txt");
    let file_r = change.join("respostas.txt");
    let old = std::fs::read_to_string(&file_p).unwrap_or_default();
    if old != text || !file_r.exists() {
        std::fs::write(&file_p, &text).unwrap();
        let _ = std::fs::remove_file(&file_r);
        eprintln!(
            "wrote {} queries to {}; run the harness and repeat the test:\n  java -cp <arnes>:<the server> Arnes {} {}",
            queries.len(),
            file_p.display(),
            file_p.display(),
            file_r.display()
        );
        return;
    }
    let replies: Vec<String> = std::fs::read_to_string(&file_r).unwrap().lines().map(str::to_owned).collect();
    assert_eq!(replies.len(), queries.len(), "the harness answered a different number of lines");
    let mut account = [0usize; 6];
    let mut errors = Vec::new();
    for (i, (p, r)) in queries.iter().zip(&replies).enumerate() {
        let r: Vec<&str> = r.split(' ').collect();
        match p {
            Query::Map => account[0] += 1,
            Query::Path { grid, start, path, ours, from_search } => {
                let matches = match (ours, r[1]) {
                    (PathCheck::Refused, "RECUSADO") => true,
                    (PathCheck::Invalid, "-1000") => true,
                    (PathCheck::Accepted { steps, path: c }, n) => {
                        n.parse::<i64>().ok() == Some(*steps as i64) && r[2] == c.to_string()
                    }
                    (PathCheck::Stopped { steps, path: c, .. }, n) => {
                        n.parse::<i64>().ok() == Some(-(*steps as i64)) && (*steps == 0 || r[2] == c.to_string())
                    }
                    _ => false,
                };
                if *from_search {
                    account[1] += 1;
                } else {
                    account[2] += 1;
                }
                if !matches {
                    errors.push(format!(
                        "line {i}: path {start} {path} (grid {grid}): ours {ours:?}, server {}",
                        r[1..].join(" ")
                    ));
                }
            }
            Query::Sight { ours } => {
                account[3] += 1;
                if (r[1] == "1") != *ours {
                    errors.push(format!("line {i}: our sight {ours}, server {}", r[1]));
                }
            }
            Query::Zone { ours } => {
                account[4] += 1;
                let theirs: Vec<i32> =
                    if r[1] == "-" { vec![] } else { r[1].split(',').map(|x| x.parse().unwrap()).collect() };
                if &theirs != ours {
                    errors.push(format!("line {i}: our zone {ours:?}, server {theirs:?}"));
                }
            }
            Query::Dist { ours } => {
                account[5] += 1;
                if r[1].parse::<i32>().ok() != Some(*ours) {
                    errors.push(format!("line {i}: our distance {ours}, server {}", r[1]));
                }
            }
        }
    }
    eprintln!(
        "maps {}; search paths {}; random paths {}; sight {}; zones {}; distances {}; differences {}",
        account[0],
        account[1],
        account[2],
        account[3],
        account[4],
        account[5],
        errors.len()
    );
    assert!(errors.is_empty(), "{}", errors.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
}
