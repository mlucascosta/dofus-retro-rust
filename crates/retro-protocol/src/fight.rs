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

/// Effects that a spell gives as a buff with a duration and that the reference announces as
/// `GA;<effect>;<caster>;<target>,<value>,<turns>` (`Fighter.addBuff` with its message on): characteristics and their
/// losses, damage, resistances and the damage armour (265).
pub const STAT_BUFFS: &[i32] = &[
    112, 118, 119, 121, 123, 124, 125, 126, 138, 142, 152, 153, 154, 155, 156, 157, 160, 161, 162, 163, 176, 177, 178,
    210, 211, 212, 213, 214, 215, 216, 217, 218, 219, 240, 241, 242, 243, 244, 245, 246, 247, 248, 249, 265,
];

/// Fight game actions with typed fields (the generic `GA` keeps them as text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FightAction {
    /// `GA;300;<caster>;<spell>,<cell>,<sprite>,<level>,<sprite info>` (301: the same, critical hit).
    SpellCast { caster: i64, spell: u32, cell: CellId, animation: u32, level: u8, critical: bool, infos: String },
    /// `GA;302;<caster>;<spell>`: the cast failed (the reference's failure of a spell): nothing applies.
    SpellFailed { caster: i64, spell: u32 },
    /// `GA;100;<source>;<target>,<delta>`: life change (negative = damage).
    Life { source: i64, target: i64, delta: i64 },
    /// `GA;108;<source>;<target>,<amount>`: life given by a heal spell (the amount is written without a sign, as the
    /// reference does).
    Heal { source: i64, target: i64, amount: i64 },
    /// `GA;<kind>;<actor>;<target>,<delta>[,<turns>]`: points of AP (kinds 101 lost, 111 given) or MP (127 lost, 128
    /// given) that a spell takes or gives. A negative delta is written with `-`, a positive one with `+`.
    Points { kind: i32, actor: i64, target: i64, delta: i64, turns: Option<i64> },
    /// `GA;132;<caster>;<target>`: an unbewitch (132) of the target's effects (no value).
    Unbewitch { caster: i64, target: i64 },
    /// `GA;<kind>;<actor>;<target>,<points>`: points that a spell did not take because the target dodged them (308 for
    /// AP, 309 for MP). Not a change of the target.
    Dodged { kind: i32, actor: i64, target: i64, points: i64 },
    /// `GA;<kind>;<actor>;<target>,<cell>`: a fighter goes to another cell. 4: the caster teleports itself (actor and
    /// target are the caster). 5: a push (the actor is the target) or a pull (the actor is the caster), both sent as 5.
    Displace { kind: i32, actor: i64, target: i64, cell: CellId },
    /// `GA;102;<fighter>;<fighter>,<delta>`: AP change.
    Ap { target: i64, delta: i64 },
    /// `GA;129;<fighter>;<fighter>,<delta>`: MP change.
    Mp { target: i64, delta: i64 },
    /// `GA;<effect>;<caster>;<target>,<value>,<turns>`: a buff of one of [`STAT_BUFFS`] put on the target for `turns`.
    Buff { effect: i32, caster: i64, target: i64, value: i64, turns: i64 },
    /// `GA;105;<caster>;<target>,<amount>`: damage the target's armour took off a hit.
    Armour { caster: i64, target: i64, amount: i64 },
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
                infos: parts.get(4..).map(|rest| rest.join(",")).unwrap_or_default(),
            }),
            302 => Some(FightAction::SpellFailed { caster: source, spell: parts.first()?.parse().ok()? }),
            101 | 111 | 127 | 128 => {
                let target: i64 = parts.first()?.parse().ok()?;
                let delta: i64 = parts.get(1)?.trim_start_matches('+').parse().ok()?;
                let turns = parts.get(2).and_then(|t| t.parse().ok());
                Some(FightAction::Points { kind, actor: source, target, delta, turns })
            }
            308 | 309 => Some(FightAction::Dodged {
                kind,
                actor: source,
                target: parts.first()?.parse().ok()?,
                points: parts.get(1)?.parse().ok()?,
            }),
            4 | 5 => Some(FightAction::Displace {
                kind,
                actor: source,
                target: parts.first()?.parse().ok()?,
                cell: CellId(parts.get(1)?.parse().ok()?),
            }),
            108 => Some(FightAction::Heal {
                source,
                target: parts.first()?.parse().ok()?,
                amount: parts.get(1)?.trim_start_matches('+').parse().ok()?,
            }),
            132 => Some(FightAction::Unbewitch { caster: source, target: parts.first()?.parse().ok()? }),
            105 => Some(FightAction::Armour {
                caster: source,
                target: parts.first()?.parse().ok()?,
                amount: parts.get(1)?.parse().ok()?,
            }),
            k if STAT_BUFFS.contains(&k) => Some(FightAction::Buff {
                effect: k,
                caster: source,
                target: parts.first()?.parse().ok()?,
                value: parts.get(1)?.parse().ok()?,
                turns: parts.get(2)?.parse().ok()?,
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
            FightAction::SpellCast { caster, spell, cell, animation, level, critical, infos } => (
                if *critical { 301 } else { 300 },
                vec![caster.to_string(), format!("{spell},{},{animation},{level},{infos}", cell.0)],
            ),
            FightAction::SpellFailed { caster, spell } => (302, vec![caster.to_string(), spell.to_string()]),
            FightAction::Life { source, target, delta } => {
                (100, vec![source.to_string(), format!("{target},{}", signed(*delta))])
            }
            FightAction::Heal { source, target, amount } => {
                (108, vec![source.to_string(), format!("{target},{amount}")])
            }
            FightAction::Points { kind, actor, target, delta, turns } => {
                let turns = turns.map(|t| format!(",{t}")).unwrap_or_default();
                (*kind, vec![actor.to_string(), format!("{target},{}{turns}", signed(*delta))])
            }
            FightAction::Displace { kind, actor, target, cell } => {
                (*kind, vec![actor.to_string(), format!("{target},{}", cell.0)])
            }
            FightAction::Dodged { kind, actor, target, points } => {
                (*kind, vec![actor.to_string(), format!("{target},{points}")])
            }
            FightAction::Ap { target, delta } => {
                (102, vec![target.to_string(), format!("{target},{}", signed(*delta))])
            }
            FightAction::Mp { target, delta } => {
                (129, vec![target.to_string(), format!("{target},{}", signed(*delta))])
            }
            FightAction::Buff { effect, caster, target, value, turns } => {
                (*effect, vec![caster.to_string(), format!("{target},{value},{turns}")])
            }
            FightAction::Armour { caster, target, amount } => {
                (105, vec![caster.to_string(), format!("{target},{amount}")])
            }
            FightAction::Unbewitch { caster, target } => (132, vec![caster.to_string(), target.to_string()]),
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

/// The end of a fight, read from the text that `GE` keeps (see [`read_fight_end`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FightEnd {
    /// Time of the fight in milliseconds (the first field).
    pub duration_ms: i64,
    /// The character the message is for (the second field of the header).
    pub me: i64,
    /// Fight kind (the third field of the header; 0 in our fights).
    pub kind: i64,
    /// One entry per fighter the reference server lists (the characters; monsters are not in the list).
    pub entries: Vec<FightEndEntry>,
}

/// One fighter of the end of a fight. Our reading of the reference entry (`Fight.getGE`, read only): a figure field is
/// there only in the longer form; empty fields are zero or nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FightEndEntry {
    /// Situation: 2 in the entries of a fight against monsters (the reference list is the same for winners and losers).
    pub situation: i64,
    pub id: i64,
    pub name: String,
    pub level: i64,
    pub dead: bool,
    /// Experience of the character's level: where the level starts, the experience now, where the next level starts.
    pub xp_min: i64,
    pub xp: i64,
    pub xp_max: i64,
    /// Experience won in the fight.
    pub xp_won: i64,
    /// Kamas won in the fight.
    pub kamas_won: i64,
    /// Items won, as the reference writes them (empty in our fights).
    pub items: String,
}

/// The items of a fight end entry (its `items` field): `model~quantity` separated by `,`, as the reference writes them.
/// A piece that does not read is left out, and an empty field is no item.
pub fn read_items(text: &str) -> Vec<(u32, u32)> {
    text.split(',')
        .filter_map(|piece| {
            let (model, quantity) = piece.split_once('~')?;
            Some((model.parse().ok()?, quantity.parse().ok()?))
        })
        .collect()
}

/// Reads the text of a `GE` message: `<time>[;<bonus>]|<me>|<kind>|` then one entry per fighter, each ending with `|`:
/// `2;<id>;<name>;<level>[;<figure>];<dead 1/0>;<xp min>;<xp>;<xp max>;<xp won>;<guild xp>;<mount xp>;<items>;<kamas>`.
/// The figure field is there in the longer form only (14 fields), the shorter one has 13.
pub fn read_fight_end(raw: &str) -> Result<FightEnd, ProtocolError> {
    let mut parts = raw.split('|');
    let head = parts.next().unwrap_or("");
    let time = head.split(';').next().unwrap_or("");
    let duration_ms: i64 = num(raw, time, "time")?;
    let me: i64 = num(raw, parts.next().unwrap_or(""), "character")?;
    let kind: i64 = num(raw, parts.next().unwrap_or(""), "kind")?;
    let mut entries = Vec::new();
    for entry in parts.filter(|p| !p.is_empty()) {
        let f: Vec<&str> = entry.split(';').collect();
        let rest = match f.len() {
            13 => &f[4..],
            14 => &f[5..],
            n => return Err(ProtocolError::malformed(raw, format!("a fight end entry has {n} fields"))),
        };
        let number = |text: &str, name: &str| -> Result<i64, ProtocolError> {
            if text.is_empty() {
                Ok(0)
            } else {
                num(raw, text, name)
            }
        };
        entries.push(FightEndEntry {
            situation: num(raw, f[0], "situation")?,
            id: num(raw, f[1], "id")?,
            name: f[2].to_owned(),
            level: num(raw, f[3], "level")?,
            dead: rest[0] == "1",
            xp_min: number(rest[1], "xp min")?,
            xp: number(rest[2], "xp")?,
            xp_max: number(rest[3], "xp max")?,
            xp_won: number(rest[4], "xp won")?,
            kamas_won: number(rest[8], "kamas won")?,
            items: rest[7].to_owned(),
        });
    }
    Ok(FightEnd { duration_ms, me, kind, entries })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn life_heal_and_ap_actions_round_trip_through_write_and_read() {
        let cases = [
            FightAction::Life { source: 1, target: -2000, delta: -10 },
            FightAction::Life { source: -2000, target: 1, delta: 4 },
            FightAction::Heal { source: 1, target: 1, amount: 6 },
            FightAction::Points { kind: 101, actor: 1, target: -2000, delta: -2, turns: None },
            FightAction::Points { kind: 111, actor: 1, target: 1, delta: 3, turns: Some(0) },
            FightAction::Points { kind: 127, actor: 1, target: -2000, delta: -1, turns: Some(1) },
            FightAction::Points { kind: 128, actor: 1, target: 1, delta: 1, turns: None },
            FightAction::Displace { kind: 5, actor: -2000, target: -2000, cell: CellId(241) },
            FightAction::Displace { kind: 5, actor: 1, target: -2000, cell: CellId(200) },
            FightAction::Displace { kind: 4, actor: 1, target: 1, cell: CellId(199) },
            FightAction::Dodged { kind: 308, actor: 1, target: -2000, points: 2 },
            FightAction::Dodged { kind: 309, actor: 1, target: -2000, points: 1 },
            FightAction::Ap { target: 1, delta: -3 },
            FightAction::Mp { target: 1, delta: -2 },
        ];
        for action in cases {
            let (kind, text) = action.write();
            assert_eq!(FightAction::read(kind, &text), Some(action.clone()), "kind {kind}");
        }
    }

    #[test]
    fn a_heal_is_written_as_a_108_action_without_a_plus_sign() {
        let (kind, text) = FightAction::Heal { source: 1, target: 1, amount: 6 }.write();
        assert_eq!((kind, text), (108, vec!["1".to_owned(), "1,6".to_owned()]));
        let read = FightAction::read(108, &["1".to_owned(), "1,+6".to_owned()]);
        assert_eq!(read, Some(FightAction::Heal { source: 1, target: 1, amount: 6 }));
    }

    #[test]
    fn buff_and_armour_actions_round_trip() {
        for action in [
            FightAction::Buff { effect: 126, caster: 1, target: 1, value: 40, turns: 4 },
            FightAction::Buff { effect: 265, caster: 1, target: 2, value: 12, turns: 3 },
            FightAction::Buff { effect: 157, caster: -2000, target: 1, value: 10, turns: 2 },
            FightAction::Armour { caster: -2000, target: 1, amount: 7 },
            FightAction::Unbewitch { caster: 1, target: 2 },
        ] {
            let (kind, fields) = action.write();
            assert_eq!(FightAction::read(kind, &fields), Some(action));
        }
        let (kind, fields) = FightAction::Buff { effect: 126, caster: 1, target: 2, value: 40, turns: 4 }.write();
        assert_eq!((kind, fields.join(";")), (126, "1;2,40,4".to_string()));
    }
}
