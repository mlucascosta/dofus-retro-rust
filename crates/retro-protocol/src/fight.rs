//! Fight messages (C19): join, placement, ready, start, turns, fighter states, action start and finish, end, and the
//! typed reading of the fight game actions (`GA;300`, `GA;100`, `GA;102`, `GA;129`). Specification:
//! `ESPECIFICACOES/15-luta.md`. Formats measured on the reference server (the reference), read only.

use crate::error::ProtocolError;
use crate::ids::CellId;
use crate::path::{decode_cell, encode_cell};

/// `GJK<state>|<cancel>|<duel>|<spectator>|<time>|<kind>`: the character joined a fight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FightJoin {
    /// Fight state (2 = placement, from the reference server).
    pub state: i32,
    pub cancel_button: bool,
    pub duel: bool,
    pub spectator: bool,
    /// Placement time in milliseconds (0 = no limit).
    pub time_ms: i64,
    /// Fight kind number (meaning not checked: 0 challenge, 4 monsters on the reference server).
    pub kind: i32,
}

/// `GP<cells of team 0>|<cells of team 1>|<my team>`: placement cells, two letters per cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FightPlaces {
    pub teams: [Vec<CellId>; 2],
    pub my_team: u8,
}

/// One fighter in `GTM`: dead, or alive with life, AP, MP, cell (none when hidden) and maximum life.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FighterTurnState {
    Dead(i64),
    Alive { id: i64, life: i64, ap: i64, mp: i64, cell: Option<CellId>, max_life: i64 },
}

impl FighterTurnState {
    pub fn id(&self) -> i64 {
        match self {
            FighterTurnState::Dead(id) | FighterTurnState::Alive { id, .. } => *id,
        }
    }
}

/// Fight game actions with typed fields (the generic `GA` keeps them as text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FightAction {
    /// `GA;300;<caster>;<spell>,<cell>,<sprite>,<level>,<sprite info>` (301: the same, critical hit).
    SpellCast { caster: i64, spell: u32, cell: CellId, animation: u32, level: u8, critical: bool },
    /// `GA;100;<source>;<target>,<delta>`: life change (negative = damage).
    Life { source: i64, target: i64, delta: i64 },
    /// `GA;102;<fighter>;<fighter>,<delta>`: AP change.
    Ap { target: i64, delta: i64 },
    /// `GA;129;<fighter>;<fighter>,<delta>`: MP change.
    Mp { target: i64, delta: i64 },
}

impl FightAction {
    /// Reads the fields of a generic game action (`kind` and the fields after it); `None` if it is not one of these.
    pub fn read(kind: i32, fields: &[String]) -> Option<Self> {
        let [first, second] = fields else { return None };
        let source: i64 = first.parse().ok()?;
        let parts: Vec<&str> = second.split(',').collect();
        match kind {
            300 | 301 => Some(FightAction::SpellCast {
                caster: source,
                spell: parts.first()?.parse().ok()?,
                cell: CellId(parts.get(1)?.parse().ok()?),
                animation: parts.get(2).and_then(|x| x.parse().ok()).unwrap_or(0),
                level: parts.get(3)?.parse().ok()?,
                critical: kind == 301,
            }),
            100 | 102 | 129 => {
                let target: i64 = parts.first()?.parse().ok()?;
                let delta: i64 = parts.get(1)?.trim_start_matches('+').parse().ok()?;
                Some(match kind {
                    100 => FightAction::Life { source, target, delta },
                    102 => FightAction::Ap { target, delta },
                    _ => FightAction::Mp { target, delta },
                })
            }
            _ => None,
        }
    }

    /// The same action as `(kind, fields)` for `GA;<kind>;<fields>`.
    pub fn write(&self) -> (i32, Vec<String>) {
        let signed = |d: i64| if d >= 0 { format!("+{d}") } else { d.to_string() };
        match self {
            FightAction::SpellCast { caster, spell, cell, animation, level, critical } => (
                if *critical { 301 } else { 300 },
                vec![caster.to_string(), format!("{spell},{},{animation},{level},", cell.0)],
            ),
            FightAction::Life { source, target, delta } => {
                (100, vec![source.to_string(), format!("{target},{}", signed(*delta))])
            }
            FightAction::Ap { target, delta } => {
                (102, vec![target.to_string(), format!("{target},{}", signed(*delta))])
            }
            FightAction::Mp { target, delta } => {
                (129, vec![target.to_string(), format!("{target},{}", signed(*delta))])
            }
        }
    }
}

fn num<T: std::str::FromStr>(text: &str, field: &str, name: &str) -> Result<T, ProtocolError> {
    field.parse().map_err(|_| ProtocolError::malformed(text, format!("{name} is not a number: {field:?}")))
}

fn cells(text: &str, s: &str) -> Result<Vec<CellId>, ProtocolError> {
    if s.len() % 2 != 0 {
        return Err(ProtocolError::malformed(text, "odd number of cell letters"));
    }
    (0..s.len()).step_by(2).map(|i| decode_cell(s.get(i..i + 2).unwrap_or(""))).collect()
}

pub(crate) fn read_join(t: &str, r: &str) -> Result<FightJoin, ProtocolError> {
    let c: Vec<&str> = r.split('|').collect();
    if c.len() < 6 {
        return Err(ProtocolError::malformed(t, "GJK needs 6 fields"));
    }
    Ok(FightJoin {
        state: num(t, c[0], "state")?,
        cancel_button: c[1] == "1",
        duel: c[2] == "1",
        spectator: c[3] == "1",
        time_ms: num(t, c[4], "time")?,
        kind: num(t, c[5], "kind")?,
    })
}

pub(crate) fn write_join(j: &FightJoin) -> String {
    format!(
        "GJK{}|{}|{}|{}|{}|{}",
        j.state,
        u8::from(j.cancel_button),
        u8::from(j.duel),
        u8::from(j.spectator),
        j.time_ms,
        j.kind
    )
}

pub(crate) fn read_places(t: &str, r: &str) -> Result<FightPlaces, ProtocolError> {
    let c: Vec<&str> = r.split('|').collect();
    if c.len() < 3 {
        return Err(ProtocolError::malformed(t, "GP needs two cell lists and the team"));
    }
    Ok(FightPlaces { teams: [cells(t, c[0])?, cells(t, c[1])?], my_team: num(t, c[2], "team")? })
}

pub(crate) fn write_places(p: &FightPlaces) -> String {
    let team = |v: &Vec<CellId>| v.iter().map(|c| encode_cell(*c)).collect::<String>();
    format!("GP{}|{}|{}", team(&p.teams[0]), team(&p.teams[1]), p.my_team)
}

/// `GIC|<id>;<cell>;1|...`: fighters changed cell in placement.
pub(crate) fn read_cell_changes(t: &str, r: &str) -> Result<Vec<(i64, CellId)>, ProtocolError> {
    r.split('|')
        .filter(|x| !x.is_empty())
        .map(|x| {
            let c: Vec<&str> = x.split(';').collect();
            if c.len() < 2 {
                return Err(ProtocolError::malformed(t, "GIC item needs id and cell"));
            }
            Ok((num(t, c[0], "id")?, CellId(num(t, c[1], "cell")?)))
        })
        .collect()
}

pub(crate) fn write_cell_changes(v: &[(i64, CellId)]) -> String {
    let mut s = String::from("GIC");
    for (id, c) in v {
        s.push_str(&format!("|{id};{};1", c.0));
    }
    s
}

pub(crate) fn read_ids(t: &str, r: &str) -> Result<Vec<i64>, ProtocolError> {
    r.split('|').filter(|x| !x.is_empty()).map(|x| num(t, x, "fighter")).collect()
}

pub(crate) fn read_turn_states(t: &str, r: &str) -> Result<Vec<FighterTurnState>, ProtocolError> {
    r.split('|')
        .filter(|x| !x.is_empty())
        .map(|x| {
            let c: Vec<&str> = x.split(';').collect();
            let id = num(t, c[0], "fighter")?;
            match c.get(1) {
                Some(&"1") => Ok(FighterTurnState::Dead(id)),
                Some(&"0") if c.len() >= 8 => Ok(FighterTurnState::Alive {
                    id,
                    life: num(t, c[2], "life")?,
                    ap: num(t, c[3], "AP")?,
                    mp: num(t, c[4], "MP")?,
                    cell: if c[5] == "-1" { None } else { Some(CellId(num(t, c[5], "cell")?)) },
                    max_life: num(t, c[7], "maximum life")?,
                }),
                _ => Err(ProtocolError::malformed(t, "GTM item is neither dead nor alive with 8 fields")),
            }
        })
        .collect()
}

pub(crate) fn write_turn_states(v: &[FighterTurnState]) -> String {
    let mut s = String::from("GTM");
    for f in v {
        match f {
            FighterTurnState::Dead(id) => s.push_str(&format!("|{id};1")),
            FighterTurnState::Alive { id, life, ap, mp, cell, max_life } => {
                let cell = cell.map_or("-1".to_owned(), |c| c.0.to_string());
                s.push_str(&format!("|{id};0;{life};{ap};{mp};{cell};;{max_life}"));
            }
        }
    }
    s
}
