//! Fight messages (C19): join, placement, ready, start, turns, fighter states, action start and finish, end, and the
//! typed reading of the fight game actions (`GA;300`, `GA;100`, `GA;102`, `GA;129`). Specification:
//! `ESPECIFICACOES/15-luta.md`. Formats measured on the game, read only.

use crate::error::ProtocolError;
use crate::ids::CellId;
use crate::path::{decode_cell, encode_cell};

/// `GJK<state>|<cancel>|<duel>|<spectator>|<time>|<kind>`: the character joined a fight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FightJoin {
    /// Fight state (2 = placement, from the game).
    pub state: i32,
    pub cancel_button: bool,
    pub duel: bool,
    pub spectator: bool,
    /// Placement time in milliseconds (0 = no limit).
    pub time_ms: i64,
    /// Fight kind number (meaning not checked: 0 challenge, 4 monsters on the game).
    pub kind: i32,
}

/// One team of an entry of the fights list (`fL`): the kind of its side (0 players, 1 monsters), its alignment and its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamListing {
    pub kind: u8,
    pub alignment: i32,
    pub size: u32,
}

/// One fight of the list the map gives (`fL<id>;<start>;<kind>,<alignment>,<size>;<kind>,<alignment>,<size>|...`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FightListing {
    pub id: i64,
    /// When the fight began (the game's clock); None while it is still in placement (written `-1`).
    pub started: Option<i64>,
    pub teams: [TeamListing; 2],
}

impl FightListing {
    /// Reads one entry of the list.
    pub fn read(text: &str) -> Option<FightListing> {
        let mut f = text.split(';');
        let id = f.next()?.parse().ok()?;
        let started = match f.next()?.parse::<i64>().ok()? {
            -1 => None,
            t => Some(t),
        };
        let mut team = || {
            let mut t = f.next()?.split(',');
            Some(TeamListing {
                kind: t.next()?.parse().ok()?,
                alignment: t.next()?.parse().ok()?,
                size: t.next()?.parse().ok()?,
            })
        };
        let teams = [team()?, team()?];
        Some(FightListing { id, started, teams })
    }

    /// The entry as the game writes it.
    pub fn write(&self) -> String {
        let t = |t: &TeamListing| format!("{},{},{}", t.kind, t.alignment, t.size);
        format!("{};{};{};{}", self.id, self.started.unwrap_or(-1), t(&self.teams[0]), t(&self.teams[1]))
    }
}

/// `fD<id>|<name>~<level>;...|<name>~<level>;...`: who is in each team of a fight of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FightDetails {
    pub id: i64,
    pub teams: [Vec<(String, i32)>; 2],
}

impl FightDetails {
    pub fn read(text: &str) -> Option<FightDetails> {
        let mut parts = text.split('|');
        let id = parts.next()?.parse().ok()?;
        let mut team = || -> Option<Vec<(String, i32)>> {
            parts
                .next()?
                .split(';')
                .filter(|e| !e.is_empty())
                .map(|e| {
                    let (name, level) = e.rsplit_once('~')?;
                    Some((name.to_owned(), level.parse().ok()?))
                })
                .collect()
        };
        let teams = [team()?, team()?];
        Some(FightDetails { id, teams })
    }

    pub fn write(&self) -> String {
        let team = |t: &[(String, i32)]| t.iter().map(|(n, l)| format!("{n}~{l};")).collect::<String>();
        format!("{}|{}|{}", self.id, team(&self.teams[0]), team(&self.teams[1]))
    }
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

/// Effects that a spell gives as a buff with a duration and that the game announces as
/// `GA;<effect>;<caster>;<target>,<value>,<turns>` (with its message on): characteristics and their
/// losses, damage, resistances and the damage armour (265).
pub const STAT_BUFFS: &[i32] = &[
    112, 118, 119, 121, 123, 124, 125, 126, 138, 142, 152, 153, 154, 155, 156, 157, 160, 161, 162, 163, 176, 177, 178,
    210, 211, 212, 213, 214, 215, 216, 217, 218, 219, 240, 241, 242, 243, 244, 245, 246, 247, 248, 249, 265,
];

/// Fight game actions with typed fields (the generic `GA` keeps them as text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FightAction {
    /// `GA;300;<caster>;<spell>,<cell>,<sprite>,<level>,<sprite info>` (301: the same, critical hit).
    SpellCast { caster: i64, spell: u32, cell: CellId, animation: i32, level: u8, critical: bool, infos: String },
    /// `GA;302;<caster>;<spell>`: the cast failed (the game's failure of a spell): nothing applies.
    SpellFailed { caster: i64, spell: u32 },
    /// `GA;303;<caster>;<cell>`: the caster strikes the cell with its weapon.
    WeaponStrike { caster: i64, cell: CellId },
    /// `GA;301;<caster>;0`: the weapon strike is a critical hit (it follows the 303).
    WeaponCritical { caster: i64 },
    /// `GA;305;<caster>;`: the weapon strike failed (the critical failure of a weapon): nothing applies, the turn ends.
    WeaponFumble { caster: i64 },
    /// `GA;100;<source>;<target>,<delta>`: life change (negative = damage).
    Life { source: i64, target: i64, delta: i64 },
    /// `GA;108;<source>;<target>,<amount>`: life given by a heal spell (the amount is written without a sign, as the
    /// the game does).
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
    /// `GA;950;<caster>;<target>,<state>,<1 or 0>`: a state put on the target (1) or taken off it (0), spec 47.
    State { caster: i64, target: i64, state: i64, on: bool },
    /// `GA;150;<actor>;<target>,<turns>`: the invisibility buff (150) is put on the target for `turns` (the line's turns
    /// minus one), or taken off with 0 turns. The actor is the caster of a put, the fighter itself when it shows up,
    /// and the caster of the buff when the buff ends (spec 43 R11).
    Invisibility { actor: i64, target: i64, turns: i64 },
    /// `GA;149;<caster>;<target>,<figure>,<value>,<turns>`: the look-change buff (149) of the target, sent again to a
    /// character that comes back into the fight (spec 41 §8 item 9).
    Morph { caster: i64, target: i64, figure: i32, value: i64, turns: i64 },
}

impl FightAction {
    /// Reads the fields of a generic game action (`kind` and the fields after it); `None` if it is not one of these.
    pub fn read(kind: i32, fields: &[String]) -> Option<Self> {
        let [first, second] = fields else { return None };
        let source: i64 = first.parse().ok()?;
        let parts: Vec<&str> = second.split(',').collect();
        match kind {
            301 if second == "0" => Some(FightAction::WeaponCritical { caster: source }),
            303 => Some(FightAction::WeaponStrike { caster: source, cell: CellId(second.parse().ok()?) }),
            305 => Some(FightAction::WeaponFumble { caster: source }),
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
            149 => Some(FightAction::Morph {
                caster: source,
                target: parts.first()?.parse().ok()?,
                figure: parts.get(1)?.parse().ok()?,
                value: parts.get(2)?.parse().ok()?,
                turns: parts.get(3)?.parse().ok()?,
            }),
            150 => Some(FightAction::Invisibility {
                actor: source,
                target: parts.first()?.parse().ok()?,
                turns: parts.get(1)?.parse().ok()?,
            }),
            950 => Some(FightAction::State {
                caster: source,
                target: parts.first()?.parse().ok()?,
                state: parts.get(1)?.parse().ok()?,
                on: *parts.get(2)? == "1",
            }),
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
            FightAction::WeaponStrike { caster, cell } => (303, vec![caster.to_string(), cell.0.to_string()]),
            FightAction::WeaponCritical { caster } => (301, vec![caster.to_string(), "0".to_owned()]),
            FightAction::WeaponFumble { caster } => (305, vec![caster.to_string(), String::new()]),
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
            FightAction::State { caster, target, state, on } => {
                (950, vec![caster.to_string(), format!("{target},{state},{}", u8::from(*on))])
            }
            FightAction::Morph { caster, target, figure, value, turns } => {
                (149, vec![caster.to_string(), format!("{target},{figure},{value},{turns}")])
            }
            FightAction::Invisibility { actor, target, turns } => {
                (150, vec![actor.to_string(), format!("{target},{turns}")])
            }
            FightAction::Armour { caster, target, amount } => {
                (105, vec![caster.to_string(), format!("{target},{amount}")])
            }
            FightAction::Unbewitch { caster, target } => (132, vec![caster.to_string(), target.to_string()]),
        }
    }
}

/// `GIE<effect>;<target>;<fields>;<duration>;<spell>`: a buff that a spell put on a fighter, as the game's
/// writes it. Each field is followed by `;` (an empty field is `;;`), so the body
/// `value;;;;` of a plain buff is four fields. The duration is the one left after the local changes of the game's
///. Specification: `ESPECIFICACOES/42-formulas.md`, R7-G1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuffPacket {
    /// The effect of the buff (101, 117,...).
    pub effect: i32,
    /// The fighter that holds the buff.
    pub target: i64,
    /// The fields between the target and the duration, without their `;` separators.
    pub fields: Vec<String>,
    /// The duration the packet announces.
    pub duration: i64,
    /// The spell that put the buff.
    pub spell: u32,
}

impl BuffPacket {
    /// The packet text, as the client reads it.
    pub fn write(&self) -> String {
        let mut text = format!("GIE{};{};", self.effect, self.target);
        for field in &self.fields {
            text.push_str(field);
            text.push(';');
        }
        text.push_str(&format!("{};{}", self.duration, self.spell));
        text
    }

    /// Reads a `GIE` packet (the inverse of [`BuffPacket::write`]).
    pub fn read(text: &str) -> Result<Self, ProtocolError> {
        let malformed = |why: &str| ProtocolError::malformed(text, why.to_owned());
        let body = text.strip_prefix("GIE").ok_or_else(|| malformed("no GIE prefix"))?;
        let parts: Vec<&str> = body.split(';').collect();
        if parts.len() < 4 {
            return Err(malformed("too few fields"));
        }
        let (head, tail) = parts.split_at(parts.len() - 2);
        let (effect, target) = (&head[0], &head[1]);
        Ok(BuffPacket {
            effect: num(text, effect, "effect")?,
            target: num(text, target, "target")?,
            fields: head[2..].iter().map(|f| (*f).to_owned()).collect(),
            duration: num(text, tail[0], "duration")?,
            spell: num(text, tail[1], "spell")?,
        })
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
    /// One entry per fighter the game lists (the characters; monsters are not in the list).
    pub entries: Vec<FightEndEntry>,
}

/// One fighter of the end of a fight. Our reading of the game entry (read only): a figure field is
/// there only in the longer form; empty fields are zero or nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FightEndEntry {
    /// Situation: 2 in the entries of a fight against monsters (the game list is the same for winners and losers).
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
    /// Items won, as the game writes them (empty in our fights).
    pub items: String,
    /// What an entry of an alignment fight adds (see [`PvpEnd`]); None in the others.
    pub pvp: Option<PvpEnd>,
}

/// The honor part of an entry of the end of an alignment fight (`2;<id>;<name>;<level>;<figure>;<dead>;<honor min>;<honor>;
/// <honor max>;<honor won>;<grade>;<dishonor>;<dishonor won>;<items>;<kamas>;0;0;0;<xp>`, 19 fields). The fields shared
/// with the other entries are read as in them: `xp_min`, `xp` and `xp_max` hold the honor bar and `xp_won` the honor won
/// (negative for a loser).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PvpEnd {
    pub grade: i64,
    pub dishonor: i64,
    pub dishonor_won: i64,
}

/// The items of a fight end entry (its `items` field): `model~quantity` separated by `,`, as the game writes them.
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
        if f.len() == PVP_ENTRY_FIELDS {
            entries.push(read_pvp_entry(raw, &f)?);
            continue;
        }
        let padded: Vec<&str>;
        let rest = match f.len() {
            // the entry of a loser of a duel: the figure is empty and the gains are not there
            13 if f[4].is_empty() => {
                padded = f[5..].iter().copied().chain(std::iter::repeat("")).take(9).collect();
                &padded[..]
            }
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
            pvp: None,
        });
    }
    Ok(FightEnd { duration_ms, me, kind, entries })
}

/// Fields of an entry of an alignment fight (see [`PvpEnd`]).
const PVP_ENTRY_FIELDS: usize = 19;

/// Reads one entry of an alignment fight; `f` has `PVP_ENTRY_FIELDS` fields. Empty numbers are zero.
fn read_pvp_entry(raw: &str, f: &[&str]) -> Result<FightEndEntry, ProtocolError> {
    let number = |text: &str, name: &str| -> Result<i64, ProtocolError> {
        if text.is_empty() {
            Ok(0)
        } else {
            num(raw, text, name)
        }
    };
    Ok(FightEndEntry {
        situation: num(raw, f[0], "situation")?,
        id: num(raw, f[1], "id")?,
        name: f[2].to_owned(),
        level: num(raw, f[3], "level")?,
        dead: f[5] == "1",
        xp_min: number(f[6], "honor min")?,
        xp: number(f[7], "honor")?,
        xp_max: number(f[8], "honor max")?,
        xp_won: number(f[9], "honor won")?,
        kamas_won: number(f[14], "kamas won")?,
        items: f[13].to_owned(),
        pvp: Some(PvpEnd {
            grade: number(f[10], "grade")?,
            dishonor: number(f[11], "dishonor")?,
            dishonor_won: number(f[12], "dishonor won")?,
        }),
    })
}

/// The fighter line of a character in a fight: the game's inside
/// (spec 43, R7-J1). Fields are in the order the game writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeroLine {
    pub cell: i32,
    pub id: i64,
    pub name: String,
    pub class: i32,
    pub figure: i32,
    pub size: i32,
    pub sex: i32,
    pub level: i32,
    pub alignment: i32,
    pub grade: i32,
    /// Whether the wings are shown; the grade is written only then (0 otherwise).
    pub show_wings: bool,
    /// Dishonour is written as a fifth faction part `1`, only when the wings are shown and there is dishonour.
    pub dishonoured: bool,
    /// The three colours; `None` is written as `-1`.
    pub colors: [Option<u32>; 3],
    /// The equipment text; not read yet, written as it is given.
    pub stuff: String,
    pub life: i64,
    /// Characteristics by effect 111, 128, 214, 210, 213, 211, 212, 160, 161, in that order (the game's order).
    pub stats: [i64; 9],
    pub team: u8,
    /// The mount colours, already encoded, when the character rides a mount.
    pub mount: Option<String>,
}

/// `[GM|]<prefix><cell>;1;0;<id>;<name>;...;<team>[;<mount>]`: a character's fighter line, with the prefix `+` (added)
/// or `~` (updated) and `GM|` only when `with_gm` is set (the game's).
pub fn write_hero_line(line: &HeroLine, prefix: char, with_gm: bool) -> String {
    let color = |c: &Option<u32>| c.map_or("-1".to_owned(), |v| format!("{v:x}"));
    let mut faction = vec![
        line.alignment.to_string(),
        "0".to_owned(),
        if line.show_wings { line.grade.to_string() } else { "0".to_owned() },
        (line.level as i64 + line.id).to_string(),
    ];
    if line.show_wings && line.dishonoured {
        faction.push("1".to_owned());
    }
    let mut fields = vec![
        format!("{}{}{}", if with_gm { "GM|" } else { "" }, prefix, line.cell),
        "1".to_owned(),
        "0".to_owned(),
        line.id.to_string(),
        line.name.clone(),
        line.class.to_string(),
        format!("{}^{}", line.figure, line.size),
        line.sex.to_string(),
        line.level.to_string(),
        faction.join(","),
        color(&line.colors[0]),
        color(&line.colors[1]),
        color(&line.colors[2]),
        line.stuff.clone(),
        line.life.to_string(),
    ];
    fields.extend(line.stats.iter().map(i64::to_string));
    fields.push(line.team.to_string());
    if let Some(mount) = &line.mount {
        fields.push(mount.clone());
    }
    fields.join(";")
}

/// Reads a fighter line written by `write_hero_line`, returning its prefix with it. Fails on a missing field.
pub fn read_hero_line(t: &str) -> Result<(char, HeroLine), ProtocolError> {
    let body = t.strip_prefix("GM|").unwrap_or(t);
    let f: Vec<&str> = body.split(';').collect();
    if f.len() < 25 {
        return Err(ProtocolError::malformed(t, "a character fighter line needs 25 fields"));
    }
    let mut head = f[0].chars();
    let prefix = head.next().ok_or_else(|| ProtocolError::malformed(t, "no prefix"))?;
    let cell: i32 = num(t, head.as_str(), "cell")?;
    let level: i32 = num(t, f[8], "level")?;
    let id: i64 = num(t, f[3], "id")?;
    let faction: Vec<&str> = f[9].split(',').collect();
    if faction.len() < 4 {
        return Err(ProtocolError::malformed(t, "the faction part needs four values"));
    }
    let (figure, size) = f[6].split_once('^').ok_or_else(|| ProtocolError::malformed(t, "figure and size need a ^"))?;
    let color = |s: &str| -> Result<Option<u32>, ProtocolError> {
        if s == "-1" {
            Ok(None)
        } else {
            u32::from_str_radix(s, 16)
                .map(Some)
                .map_err(|_| ProtocolError::malformed(t, format!("colour is not hexadecimal: {s:?}")))
        }
    };
    let mut stats = [0i64; 9];
    for (i, slot) in stats.iter_mut().enumerate() {
        *slot = num(t, f[15 + i], "characteristic")?;
    }
    let show_wings = faction[2] != "0";
    let line = HeroLine {
        cell,
        id,
        name: f[4].to_owned(),
        class: num(t, f[5], "class")?,
        figure: num(t, figure, "figure")?,
        size: num(t, size, "size")?,
        sex: num(t, f[7], "sex")?,
        level,
        alignment: num(t, faction[0], "alignment")?,
        grade: num(t, faction[2], "grade")?,
        show_wings,
        dishonoured: show_wings && faction.len() > 4,
        colors: [color(f[10])?, color(f[11])?, color(f[12])?],
        stuff: f[13].to_owned(),
        life: num(t, f[14], "life")?,
        stats,
        team: num(t, f[24], "team")?,
        mount: (f.len() > 25).then(|| f[25..].join(";")),
    };
    Ok((prefix, line))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_invisibility_action_is_written_and_read_back_as_the_game_sends_it() {
        // `GA;150;<actor>;<target>,<turns>` (spec 43 R11): the put carries the turns minus one
        let put = FightAction::Invisibility { actor: 1, target: -2000, turns: 1 };
        let (kind, fields) = put.write();
        assert_eq!((kind, fields.clone()), (150, vec!["1".to_string(), "-2000,1".to_string()]));
        assert_eq!(FightAction::read(kind, &fields), Some(put));
        let shown = FightAction::Invisibility { actor: 7, target: 7, turns: 0 };
        let (kind, fields) = shown.write();
        assert_eq!(FightAction::read(kind, &fields), Some(shown));
    }

    #[test]
    fn the_look_change_action_is_written_and_read_back() {
        let morph = FightAction::Morph { caster: 3, target: 5, figure: 40, value: 7, turns: 2 };
        let (kind, fields) = morph.write();
        assert_eq!((kind, fields.clone()), (149, vec!["3".to_string(), "5,40,7,2".to_string()]));
        assert_eq!(FightAction::read(kind, &fields), Some(morph));
    }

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
    fn a_gie_buff_packet_round_trips_with_its_fields() {
        let plain = BuffPacket {
            effect: 101,
            target: 2,
            fields: vec!["1".into(), "".into(), "".into(), "".into()],
            duration: 1,
            spell: 249,
        };
        assert_eq!(plain.write(), "GIE101;2;1;;;;1;249");
        assert_eq!(BuffPacket::read(&plain.write()), Ok(plain));
        let jet = BuffPacket {
            effect: 108,
            target: -2000,
            fields: vec!["3".into(), "9".into(), "9".into(), "".into()],
            duration: 0,
            spell: 1,
        };
        assert_eq!(jet.write(), "GIE108;-2000;3;9;9;;0;1");
        assert_eq!(BuffPacket::read(&jet.write()), Ok(jet));
        let negative = BuffPacket {
            effect: 106,
            target: 1,
            fields: vec!["-1".into(), "5".into(), "10".into(), "".into()],
            duration: -2,
            spell: 900,
        };
        assert_eq!(BuffPacket::read(&negative.write()), Ok(negative));
    }

    #[test]
    fn a_gie_packet_that_is_not_a_gie_is_refused() {
        assert!(BuffPacket::read("GA;101;1;1,2,3").is_err());
        assert!(BuffPacket::read("GIE101;2;1").is_err());
    }

    #[test]
    fn buff_and_armour_actions_round_trip() {
        for action in [
            FightAction::Buff { effect: 126, caster: 1, target: 1, value: 40, turns: 4 },
            FightAction::Buff { effect: 265, caster: 1, target: 2, value: 12, turns: 3 },
            FightAction::Buff { effect: 157, caster: -2000, target: 1, value: 10, turns: 2 },
            FightAction::Armour { caster: -2000, target: 1, amount: 7 },
            FightAction::Unbewitch { caster: 1, target: 2 },
            FightAction::State { caster: 1, target: -2000, state: 6, on: true },
            FightAction::State { caster: 1, target: 1, state: 8, on: false },
        ] {
            let (kind, fields) = action.write();
            assert_eq!(FightAction::read(kind, &fields), Some(action));
        }
        let (kind, fields) = FightAction::Buff { effect: 126, caster: 1, target: 2, value: 40, turns: 4 }.write();
        assert_eq!((kind, fields.join(";")), (126, "1;2,40,4".to_string()));
        let (kind, fields) = FightAction::State { caster: 1, target: -2000, state: 6, on: true }.write();
        assert_eq!((kind, fields.join(";")), (950, "1;-2000,6,1".to_string()));
    }

    fn sample_hero_line() -> HeroLine {
        HeroLine {
            cell: 300,
            id: 42,
            name: "Alfa".to_owned(),
            class: 3,
            figure: 2,
            size: 100,
            sex: 1,
            level: 7,
            alignment: 1,
            grade: 4,
            show_wings: true,
            dishonoured: true,
            colors: [Some(0xff00), None, Some(0x1a2b)],
            stuff: "2c4,1d3".to_owned(),
            life: 58,
            stats: [1, 2, 3, 4, 5, 6, 7, 8, 9],
            team: 0,
            mount: None,
        }
    }

    #[test]
    fn a_character_line_round_trips_with_and_without_the_gm_prefix() {
        for (prefix, with_gm) in [('+', true), ('+', false), ('~', true)] {
            let text = write_hero_line(&sample_hero_line(), prefix, with_gm);
            assert_eq!(read_hero_line(&text), Ok((prefix, sample_hero_line())));
        }
    }

    #[test]
    fn a_character_line_is_written_in_the_game_order() {
        let text = write_hero_line(&sample_hero_line(), '+', true);
        assert_eq!(text, "GM|+300;1;0;42;Alfa;3;2^100;1;7;1,0,4,49,1;ff00;-1;1a2b;2c4,1d3;58;1;2;3;4;5;6;7;8;9;0");
    }

    #[test]
    fn wings_and_dishonour_follow_the_game_faction_rules() {
        let mut hidden = sample_hero_line();
        hidden.show_wings = false;
        hidden.grade = 0;
        hidden.dishonoured = false;
        let text = write_hero_line(&hidden, '+', false);
        // Grade and the dishonour part are 0 and absent while the wings are hidden.
        assert_eq!(text.split(';').nth(9), Some("1,0,0,49"));
        let back = read_hero_line(&text).map(|(_, l)| l);
        assert_eq!(back, Ok(hidden));

        let mut dishonour_without_wings = sample_hero_line();
        dishonour_without_wings.show_wings = false;
        dishonour_without_wings.dishonoured = true;
        let text = write_hero_line(&dishonour_without_wings, '+', false);
        assert_eq!(text.split(';').nth(9), Some("1,0,0,49"));
    }

    #[test]
    fn a_mount_colour_is_the_last_field_and_is_kept() {
        let mut mounted = sample_hero_line();
        mounted.mount = Some("3f;ab;-1".to_owned());
        let text = write_hero_line(&mounted, '+', false);
        assert!(text.ends_with(";0;3f;ab;-1"));
        assert_eq!(read_hero_line(&text).map(|(_, l)| l), Ok(mounted));
    }

    #[test]
    fn a_short_character_line_is_refused() {
        assert!(read_hero_line("GM|+300;1;0;42;Alfa;3").is_err());
    }
}
