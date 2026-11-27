//! Fight against a monster group (S8; spec 41 §4j and §4k). The character walks next to a group and the fight starts:
//! the group leaves the map, the character is told the fight (`GJK`), the placement cells (`GP`) and the fighters'
//! cells (`GIC`). Each `Gp<cell>` moves the character inside its team's cells; `GR1` marks it ready, and when it is
//! ready the fight starts: `GIC`, `GS`, the turn order (`GTL`), the fighters' states (`GTM`) and the first turn (`GTS`).
//! Then, turn by turn: the character walks (`GA001`, `GA;129` for the MP spent), casts (`GA300`), passes (`Gt`); a
//! monster walks next to the character and hits it (`GA;100`), then its turn ends (`GTF`). A team with no fighter alive
//! ends the fight (`GE`); the character goes back to its map.
//!
//! Values that are ours, not the game's (the pack has no fight places and the monster table has no life,
//! AP or MP): the placement cells are the nearest candidates to the character (team 0) and to the group (team 1), the
//! character has 50 life, 6 AP and 3 MP, a monster has 20 life plus 10 per level of its grade, 6 AP and 3 MP, and the
//! turn lasts 30 seconds, the placement 45 seconds. Our fight rules (spec 41 §4k): adjacency is the diagonal neighbour
//! (the game fight grid has only the diagonal steps); a spell without a spell folder costs 3 AP, hits for 10 life at a distance of 1 to 6
//! cells; with `--spells` it takes the cost, range and damage of its level (spec 41 §4l); a monster hits for 5 life, costs no AP and moves with its MP; a fighter at 0 life
//! is dead (`GTM;1`, the game action 103 was not found, so it is not sent).

use crate::formulas::{self, Element, FightStats, Target};
use crate::monsters::{Look, Sheet};
use crate::spells::{self, Effect, SpellLevel, SpellTable, Starting};
use retro_game::grid::{self, Grid};
use retro_game::pathfinding::{compress, expand, find_path, PathOptions};
use retro_game::sight::{self, ZoneShape};
use retro_protocol::fight::{
    write_hero_line, BuffPacket, FightAction, FightJoin, FightPlaces, FighterTurnState, HeroLine, STAT_BUFFS,
};
use retro_protocol::ids::CellId;
use retro_protocol::path::{encode_cell, MovePath};
use retro_protocol::ServerMessage;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Cells a team may be placed on, besides the one it starts from (our rule).
const PLACES_PER_TEAM: usize = 7;
/// Placement time shown to the client, in milliseconds (our value).
pub const PLACEMENT_MS: i64 = 45_000;
/// Turn time shown to the client, in milliseconds (our value).
pub const TURN_MS: i64 = 30_000;
/// Fight kind of a fight against monsters on the game.
pub const KIND_MONSTERS: i32 = 4;
/// Turns in the count of a character whose player is away (spec 41 §7).
const AWAY_TURNS: i32 = 20;
/// Time of a turn before it passes by itself, away fighter or not: the turn time and 2 seconds (spec 41 §7, §15).
const TURN_LIMIT_MS: u64 = TURN_MS as u64 + 2_000;
/// Disconnections of a character in the same fight before the next one makes it leave the fight (spec 41 §12).
const ABANDON_AFTER: i32 = 5;
/// Id of the first monster of a fight; the next ones count down (negative, so they never clash with a character).
pub const FIRST_MONSTER_ID: i64 = -2000;
/// The character's sheet for a fight: life now and at most, AP and MP of a turn (see `session`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hero {
    pub life: i64,
    pub max_life: i64,
    pub ap: i64,
    pub mp: i64,
    /// Prospection: the base (`PROSPECTION`) plus what the worn objects give.
    pub prospecting: i64,
    /// Characteristics, damage and resistances by effect id (what the worn objects give; see `formulas`).
    pub stats: FightStats,
    /// The character's fighter line without its cell, id and team, which the fight
    /// gives when the character joins (spec 43, R8-O1).
    pub line: HeroLine,
}
/// AP cost of a spell (our value).
pub const SPELL_AP: i64 = 3;
/// Life taken by a spell (our value, fixed).
pub const SPELL_DAMAGE: i64 = 10;
/// Farthest cell distance a spell reaches (our value).
pub const SPELL_RANGE: i32 = 6;
/// The AI number of the Lapino, the monster that buffs and heals its allies (spec 44 §18).
pub const LAPINO_IA: u8 = 102;
/// The IA number of the Chafer (spec 44 §77); its count per turn is [`CHAFER_COUNT`].
pub const CHAFER_IA: u8 = 100;
/// The count of the Chafer's turn: the game builds it with 4.
const CHAFER_COUNT: u8 = 4;
/// The salt of the Chafer's draws (the friend or the foe as target, the pick among the foes), apart from the others.
const CHAFER_SALT: u64 = 0xC4AF_E000_0000_0001;
/// The steps of a Lapino turn: 4, the count the game gives it (AI 102).
const LAPINO_STEPS: u8 = 4;
/// The steps of a clone's turn: 4, the count the game gives the `Blocker` (spec 44 §81).
const BLOCKER_STEPS: u8 = 4;

/// The most loop iterations one turn of IA 1 takes. A loop guard of ours, not a rule of the game (spec 44 §29, choice c).
/// The game ends a turn by its count and the AP, but a repetition of a cast does not spend a count there: a spell
/// that costs no AP and has no other limit repeats without end in the game, and only this guard stops it. Until
/// that is read (spec 44, pending), this cap is the only stop for such a spell.
const IA1_STEP_CAP: u32 = 64;

/// One item of a list of IA 1 (spec 44 §29): a cast of a spell on a fighter, or the walk that brings the monster to a
/// cast of its spell on that fighter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ia1Item {
    Cast {
        goal: i64,
        spell: u32,
        level: u8,
    },
    Walk {
        goal: i64,
        spell: u32,
        level: u8,
    },
    /// A teleport (effect 4) of the attack list of IA 2 and IA 3, on the cell the game gives (spec 44 §61).
    TeleportCast {
        goal: i64,
        spell: u32,
        level: u8,
        cell: i32,
    },
}

/// The order in which the game's hash map walks `keys` (inserted in the order given), as indexes into `keys`
/// (spec 44 §56). The table starts at 16 buckets and doubles when the entries pass 75% of it; a bucket index is
/// `hash & (buckets - 1)` with `hash = h ^ (h >>> 16)` and `h` the key as a 32-bit `int`; inside a bucket the entries keep
/// their insertion order. The trees of a crowded bucket (eight or more entries) are not reproduced: a table this small
/// never gets one (spec 44 R10, 5a).
fn hash_bucket_order(keys: &[i64]) -> Vec<usize> {
    let mut buckets = 16usize;
    while keys.len() > buckets * 3 / 4 {
        buckets *= 2;
    }
    let bucket = |key: i64| {
        let h = key as i32 as u32;
        ((h ^ (h >> 16)) as usize) & (buckets - 1)
    };
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by_key(|&i| bucket(keys[i]));
    order
}

/// The effect of the invisibility buff: a fighter that carries its buff is hidden (spec 44 R10, 3).
const INVISIBILITY_EFFECT: u32 = 150;

/// Whether a fighter is hidden: it carries the invisibility buff. The game's test for a hidden fighter (spec 44 R10, 3).
fn is_hidden(f: &Fighter) -> bool {
    f.buffs.iter().any(|b| b.effect == INVISIBILITY_EFFECT)
}

/// The spells that put the invisibility buff on their caster, not on a target: 525, 546, 547 and 548 (spec 43 R11).
const SELF_INVISIBILITY_SPELLS: [u32; 4] = [525, 546, 547, 548];

/// The turns the self-invisibility spells give the caster (spec 43 R11).
const SELF_INVISIBILITY_TURNS: i32 = 3;

/// The spells that do not reveal a hidden caster when they act (spec 43 R11).
const NO_REVEAL_SPELLS: [u32; 6] = [66, 71, 181, 196, 200, 219];

/// The spells of a monster in the order the game walks them (spec 44 R10, 5a): the game keeps them in a hash map keyed by
/// the spell id, so the order is the one of [`hash_bucket_order`] over the ids. The first of equal influences wins.
fn spells_in_game_order(spells: &[(u32, u8)]) -> Vec<(u32, u8)> {
    let ids: Vec<i64> = spells.iter().map(|&(spell, _)| i64::from(spell)).collect();
    hash_bucket_order(&ids).into_iter().map(|k| spells[k]).collect()
}

/// The base prospection of the character (`STATS_ADD_PROS`): 100, the base of the Retro. The worn objects add to it
/// (`Hero::prospecting`). It multiplies the chance of the drops by `max(prospection, 100) / 100` and lets a drop come when
/// its ceil is at most it.
pub const PROSPECTION: u32 = 100;

/// Spell level sent in the action (our value; spell tables are not used yet).
const SPELL_LEVEL: u8 = 1;

/// One fighter of the fight. `max_*` are the values it gets back at the start of each of its turns; `spells` are the
/// spells of a monster grade as (spell, level), empty for the character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fighter {
    pub id: i64,
    pub team: u8,
    pub life: i64,
    pub max_life: i64,
    pub ap: i64,
    pub max_ap: i64,
    pub mp: i64,
    pub max_mp: i64,
    pub cell: i32,
    pub spells: Vec<(u32, u8)>,
    /// Characteristics, damage and resistances by effect id, read by the formulas (`formulas::damage`).
    pub stats: FightStats,
    /// Effects with a duration put on this fighter (spec 43, group 4).
    pub buffs: Vec<Buff>,
    /// The fighter that summoned this one ), None for a character or a monster of the group. A summon
    /// does not count for the end of the fight and dies with its summoner (see [`Fight::summon`]).
    pub summoner: Option<i64>,
    /// True for the clone of a character made by effect 180 (spec 43 R7-J2). It is not a summon of the
    /// limit of effect 181: the game does not count it (no at 180).
    pub clone: bool,
    /// The AI number of the monster (spec 44); `0` for the character and for a monster whose AI is not ported.
    pub ia: u8,
    /// The state the AI keeps from one turn to the next (spec 44 §18); the default for the others.
    pub ia_state: IaState,
    /// The casts of this fighter that still count for the limits of its spells (spec 43, launch rules).
    pub launched: Vec<Launch>,
    /// The characteristics the effect 788 gave this fighter in this fight, with the total of each (spec 43, R9-788).
    pub punishments: Vec<(u32, i64)>,
    /// The states the fighter has (spec 47): the number of each state and its turns. A state put with 0 turns is not kept.
    pub states: BTreeMap<i64, i32>,
    /// The monster of the fighter (its number in the monster table), None for a character or a clone (spec 47 §24).
    pub template: Option<u32>,
    /// The fighter this one carries (effect 50), None when it carries nobody (spec 47 §24).
    pub carrying: Option<i64>,
    /// The fighter that carries this one (effect 50), None when it is not carried (spec 47 §24).
    pub carried_by: Option<i64>,
}

/// A cast that still counts for the limits of a spell: the spell, the fighter on the target cell (None for an empty
/// cell) and the turns left before the spell can be cast again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Launch {
    pub spell: u32,
    pub target: Option<i64>,
    pub cooldown: i32,
}

/// The state a monster's AI keeps between its turns: the game's `flag` and `stop` (Lapino, spec 44 §18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IaState {
    pub flag: i8,
    pub stop: bool,
}

/// What the Chafer keeps through its turn: the game's `flag`, `target` and `stop` (spec 44 §77). The game builds
/// a new Chafer each turn, so this state starts over each turn.
#[derive(Debug, Clone, Copy)]
struct ChaferState {
    flag: i8,
    target: Option<i64>,
    stop: bool,
}

/// An effect with a duration on a fighter: its id and value, the turns left (the game's count, see
/// [`Fight::add_buff`]; negative lasts the whole fight), who cast it and with which spell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buff {
    pub effect: u32,
    pub value: i64,
    pub turns: i32,
    pub caster: i64,
    pub spell: u32,
    /// Whether an unbewitch (132) takes it off: false for the 101 and 127 losses put by
    /// a spell that is not in [`DEBUFF_SPELLS`], and for the effect 293.
    pub debuffable: bool,
    /// The effect a damage, life steal or heal over time (91 to 100, 108) applies again at the start of the holder's
    /// turn, with its dice (ours for the list); None for the other buffs.
    pub over_time: Option<Effect>,
    /// The line of a buff that reacts when its holder takes damage: the effects 79 (damage multiplied or turned into
    /// a heal), 788 (a characteristic gained, up to a cap) and 606 to 609 and 611 (the dice of the characteristic the
    /// buff holds). None for the other buffs.
    pub on_hit: Option<Effect>,
    /// The state a 950 buff puts on its holder, taken off when the buff ends (spec 47 §5); None for the other buffs.
    pub state: Option<i64>,
}

/// The effects that act at the start of the holder's turn when they are buffs (the game's list, read
/// not yet confirmed against the game: to be checked. In this order.
const OVER_TIME_EFFECTS: [u32; 11] = [91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 108];

/// Spells whose buffs the game counts as debuffable: their losses of AP or MP can be taken off.
const DEBUFF_SPELLS: [u32; 31] = [
    1, 4, 5, 6, 7, 14, 18, 20, 45, 89, 99, 115, 126, 127, 159, 167, 168, 171, 192, 197, 284, 431, 433, 437, 441, 443,
    511, 513, 686, 701, 704,
];

/// Spells whose buffs are counted down at the end of the caster's turn, not of the wearer's (the game's shields:
///), and get one more turn when cast on someone else.
const SHIELD_SPELLS: [u32; 8] = [1, 4, 5, 6, 7, 14, 18, 20];

/// Damage reduction buff (105): taken off hits like an armour, without a message when put.
const REDUCTION_BUFF: u32 = 105;
/// Damage armour buff (265).
const ARMOUR_BUFF: u32 = 265;
/// Vitality buff (125): while it lasts it adds to the life and to the maximum life.
/// The loss 153 does not touch the life in the game: it only lowers the characteristic.
const VITALITY_BUFF: u32 = 125;

/// Characteristic steals (266 to 271): the target gets the loss, the caster gets the characteristic, both as buffs
/// (`_271`): (steal, loss on the target, gain on the caster).
const CHARACTERISTIC_STEALS: [(u32, u32, u32); 6] =
    [(266, 152, 123), (267, 153, 125), (268, 154, 119), (269, 155, 126), (270, 156, 124), (271, 157, 118)];

fn is_buff(effect: u32) -> bool {
    effect == REDUCTION_BUFF
        || STAT_BUFFS.contains(&(effect as i32))
        || CHARACTERISTIC_STEALS.iter().any(|(steal, _, _)| *steal == effect)
}

/// Keeps the buffs of `f` that `keep` accepts (it may count their turns down). A vitality buff that goes takes its value off
/// the life and the maximum life again, as the game reads them (is the raw life plus the buff).
/// The states that dropped 950 buffs take off come back as (state, caster of the buff): the state goes with its buff
/// (spec 47 §5). The caller sends their packets.
fn drop_buffs(f: &mut Fighter, mut keep: impl FnMut(&mut Buff) -> bool) -> Vec<(i64, i64)> {
    let mut vitality = 0;
    let mut lapsed = Vec::new();
    f.buffs.retain_mut(|b| {
        let kept = keep(b);
        if !kept && b.effect == VITALITY_BUFF {
            vitality += b.value;
        }
        if !kept {
            if let Some(state) = b.state {
                lapsed.push((state, b.caster));
            }
        }
        kept
    });
    for (state, _) in &lapsed {
        f.states.remove(state);
    }
    f.life -= vitality;
    f.max_life -= vitality;
    lapsed
}

/// A fight on the server: the fighters (the character first), the placement cells of both teams, the ready state, and
/// the turns (`order` and `current`, the index of the fighter who plays).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fight {
    /// The characters fighting, team 0, in the order they joined (each action names its character; `Fight::join_hero`).
    pub heroes: Vec<i64>,
    pub fighters: Vec<Fighter>,
    /// The sheets a summon (effect 181) may take, by (monster, grade); empty unless the fight was given them with
    /// `with_summon_sheets`, so a summon effect does nothing in a fight without them.
    pub summon_sheets: BTreeMap<(u32, u8), Sheet>,
    /// The fighter line of each character of the fight, by id (spec 43, R8-O2).
    pub hero_lines: BTreeMap<i64, HeroLine>,
    /// The look of each monster of the group, by id: what its fighter line is written from (spec 43, R8-O2).
    pub monster_looks: BTreeMap<i64, Look>,
    pub places: [Vec<i32>; 2],
    pub started: bool,
    /// Turn order: fighter ids.
    pub order: Vec<i64>,
    /// Index in `order` of the fighter who plays.
    pub current: usize,
    /// Number of the next action sequence (`GA<n>`).
    actions: u32,
    /// Number of the tackle draws taken so far in the fight: each draw takes the next one, so two draws on the same
    /// action number differ (spec 47 §21). Tackles take no action number.
    tackle_draws: u32,
    /// Level and reward of each monster of the group that fights (the ones that got a cell).
    foes: Vec<(u32, crate::monsters::Reward)>,
    /// The drops of each monster of `foes` (the rules of its grade) and the seed of the rolls of the fight.
    drops: Vec<Vec<crate::monsters::DropRule>>,
    seed: u64,
    /// Prospection of each character of the fight (id, value): it multiplies its chances and lets a drop come when its
    /// ceil is at most it.
    prospects: Vec<(i64, i64)>,
    /// Characters that said ready (`GR1`); the fight starts when every character of team 0 is ready.
    ready: Vec<i64>,
    /// Map of the fight and the monster group it is against (set by the session that starts it), None for a group
    /// that is not on a map (tests). The group comes back on its map when the fight is lost.
    pub map: u32,
    pub group: Option<i64>,
    /// Characters whose player is away (disconnected) in this fight, with their count and name (spec 41 §7). Such a
    /// character keeps its place and its turns; empty while every character is connected.
    pub away: BTreeMap<i64, Away>,
    /// The away fighter whose turn the clock is counting, and the millisecond it began (spec 41 §7); None otherwise.
    away_since: Option<(i64, u64)>,
    /// Disconnections of each character in this fight: a reconnection does not take them off (spec 41 §12).
    disconnections: BTreeMap<i64, i32>,
    /// Characters that left the fight dead, at zero in their count or by the sixth disconnection (spec 41 §11, §12).
    left: BTreeSet<i64>,
    /// Millisecond the placement began, when the fight was created (spec 41 §19); None until the caller sets it.
    placement_since: Option<u64>,
    /// The fighter whose turn the clock counts, and the millisecond its turn began (spec 41 §18); None between turns.
    turn_since: Option<(i64, u64)>,
}

/// What the clock of the fight did at one tick (spec 41 §7 and §11): the count message, and whether the turn of the away
/// fighter has run its time (`due`) or its count is at zero (`gone`).
#[derive(Debug, Default)]
pub struct AwayTick {
    pub messages: Vec<ServerMessage>,
    pub due: bool,
    pub gone: bool,
}

/// A character whose player is away in a fight (spec 41 §7): the turns left in its count, and its name for the
/// messages about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Away {
    pub turns: i32,
    pub name: String,
}

/// The character as the end of a fight shows it: name, figure, level and its experience bar (`xp_min` where the level
/// starts, `xp` now, `xp_max` where the next one starts).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub name: String,
    pub figure: u32,
    pub level: u32,
    pub xp_min: u64,
    pub xp: u64,
    pub xp_max: u64,
}

/// What a character wins by beating the group: experience and kamas (see `Fight::gain`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gain {
    pub xp: u64,
    pub kamas: u64,
}

/// What one character gets at the end of a fight, for its own entry of `GE` (see `Fight::end_for`): its gain, its sheet
/// after the fight and the items it won.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ending {
    pub hero: i64,
    pub gain: Gain,
    pub who: Who,
    pub items: Vec<(u32, u32)>,
}

/// The salt of the failure draw of a cast (spec 43): the draw has its own seed, apart from the effects' draws.
const FAILURE_SALT: u64 = 0xFA11_0000_0000_0001;

/// The salt of the critical draw of a cast (spec 43), apart from the failure's and the effects' draws.
const CRITICAL_SALT: u64 = 0xC217_0000_0000_0002;

/// The salt of the draw of the summon cell (spec 44 §37): the draw is not the failure or the critical.
const SUMMON_CELL_SALT: u64 = 0x5C3E_0000_0000_0003;

/// The salt of the tackle draws of a walk (spec 47 §16), apart from the others.
const TACKLE_SALT: u64 = 0x7AC1_E000_0000_0004;

/// (spec 44 §76): the two cells are neighbours on one of the four diagonal directions `b`, `d`,
/// `f` and `h`, the only ones a fight walks on.
fn is_next_to(grid: &Grid, a: i32, b: i32) -> bool {
    [1u8, 3, 5, 7].into_iter().any(|d| grid.neighbor(a, d, false) == b)
}

/// (spec 44 §77): the steps from `a` to `b` along one of the four diagonals `b`,
/// `d`, `f` and `h`; 0 when `b` is on none of them (the game's walk finds no direction and counts nothing).
fn diagonal_steps(grid: &Grid, a: i32, b: i32) -> i32 {
    for d in [1u8, 3, 5, 7] {
        let mut c = a;
        for k in 1..=64 {
            c = grid.neighbor(c, d, false);
            if c < 0 {
                break;
            }
            if c == b {
                return k;
            }
        }
    }
    0
}

/// Whether a draw from 1 to `rate` gives `rate`: a chance of 1 in `rate`; never when `rate` is 0 (no draw).
fn one_in(seed: u64, rate: i64) -> bool {
    rate > 0 && (roll(seed, 0) % rate as u64) + 1 == rate as u64
}

/// One roll of splitmix64 for `seed` and `index`: the same fight always gives the same kamas.
fn roll(seed: u64, index: u64) -> u64 {
    let mut z = seed.wrapping_add(index.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Placement cells of a map: active, walkable outside fights, not on the edge, and not `blocked` (exits, NPCs, the group).
pub fn placement_cells(grid: &Grid, blocked: impl Fn(i32) -> bool) -> Vec<i32> {
    (0..grid.count() as i32)
        .filter(|&c| grid.cell(c).is_some_and(|g| g.active && g.movement >= 1) && !grid.on_edge(c) && !blocked(c))
        .collect()
}

/// The cells of `candidates` nearest to `from` (ties by cell number), at most `n`.
fn nearest(grid: &Grid, from: i32, candidates: &[i32], n: usize) -> Vec<i32> {
    let mut cells: Vec<i32> = candidates.to_vec();
    cells.sort_by_key(|&c| (grid.distance(from, c), c));
    cells.truncate(n);
    cells
}

/// Whether a spell effect takes something from an enemy: life (the direct damage 96 to 100 and the life steal 91 to 95),
/// AP (removal 101, steal 84), MP (steal 77), or moves it (push 5, pull 6).
/// Whether fighter `f` passes the target number `te` of an effect that `caster` casts: every
/// bit set must hold. Bit 0: not an ally; 1: not the caster; 2: an ally; 3: a summon; 4: not a summon; 5: the caster;
/// 6: an ally and not the caster; 10: nobody. The other bits are not read yet (spec 44, pending).
fn passes(te: u32, caster: &Fighter, f: &Fighter) -> bool {
    let ally = f.team == caster.team;
    let itself = f.id == caster.id;
    let summon = f.summoner.is_some();
    (te & 1 == 0 || !ally)
        && (te & 2 == 0 || !itself)
        && (te & 4 == 0 || ally)
        && (te & 8 == 0 || summon)
        && (te & 16 == 0 || !summon)
        && (te & 32 == 0 || itself)
        && (te & 64 == 0 || (ally && !itself))
        && (te & 1024) == 0
}

/// `GA<n>;<kind>;...` for a fight action.
fn game(action: Option<u32>, fight_action: FightAction) -> ServerMessage {
    let (kind, fields) = fight_action.write();
    ServerMessage::GameAction { action, kind, fields }
}

/// The turns a `GIE` packet announces for a buff stored with `stored` turns (after the buff is
/// stored: the game takes one turn off for a spell of the list 1, 4, 5, 6, 7, 14, 18, 20 cast on someone else,
/// and then, unless the effect is 950 or the spell 446, for a spell 101, 114 or 170 one turn off when it is not 0, and
/// for any other spell one turn off when the caster is the holder). Specification: `42-formulas.md`, R7-G1.
fn local_buff_turns(stored: i32, holder: i64, caster: i64, effect: u32, spell: u32) -> i32 {
    let mut turns = stored;
    if holder != caster && SHIELD_SPELLS.contains(&spell) {
        turns -= 1;
    }
    if effect != 950 && spell != 446 {
        if matches!(spell, 101 | 114 | 170) {
            if turns != 0 {
                turns -= 1;
            }
        } else if holder == caster {
            turns -= 1;
        }
    }
    turns
}

/// The four fields of a `GIE` body, each followed by its `;` (the last one is empty).
fn fields4(a: &str, b: &str, c: &str) -> [String; 4] {
    [a.to_owned(), b.to_owned(), c.to_owned(), String::new()]
}

/// The lowest and highest value of a dice as the game's and give them, not the range
/// of a draw: `count + add` and `count * faces + add`. No dice gives `0;0`.
fn jet_bounds(dice: Option<spells::Dice>) -> (i64, i64) {
    dice.map_or((0, 0), |d| (d.count + d.add, d.count * d.faces + d.add))
}

/// The fields of the `GIE` packet after the target (its switch on the effect). `line` is the effect of
/// the spell's line, whose raw arguments some packets read; None takes the drawn value of the buff (the losses and gains of
/// AP and MP). Specification: `42-formulas.md`, R7-G1 and R8-N2.
fn gie_fields(b: &Buff, spell: u32, line: Option<&Effect>) -> [String; 4] {
    let Some(e) = line else { return fields4(&b.value.to_string(), "", "") };
    match e.id {
        106 => fields4("-1", &b.value.to_string(), "10"),
        79 => fields4(&e.min.to_string(), &e.max.to_string(), &e.third.to_string()),
        950 => fields4(&e.third.to_string(), "", &e.third.to_string()),
        108 | 606..=609 | 611 => {
            let (low, high) = jet_bounds(e.dice);
            fields4(&low.to_string(), &high.to_string(), &high.to_string())
        }
        788 => fields4("", &e.max.to_string(), &e.third.to_string()),
        91..=100 | 107 | 114 | 165 | 781 | 782 if e.max == -1 || matches!(spell, 82 | 94) => {
            fields4(&e.min.to_string(), "", "")
        }
        91..=100 | 107 | 114 | 165 | 781 | 782 => fields4(&e.min.to_string(), &e.max.to_string(), ""),
        _ => fields4(&b.value.to_string(), "", ""),
    }
}

/// The `GIE` packet of a buff: the fields of [`gie_fields`] and the turns left after the local
/// change of `local_buff_turns`. Specification: `42-formulas.md`, R7-G1 and R8-N2.
fn gie_packet(b: &Buff, holder: i64, caster: i64, spell: u32, line: Option<&Effect>) -> BuffPacket {
    BuffPacket {
        effect: b.effect as i32,
        target: holder,
        fields: gie_fields(b, spell, line).to_vec(),
        duration: i64::from(local_buff_turns(b.turns, holder, caster, b.effect, spell)),
        spell,
    }
}

/// The `GIE108` that the effect 788 sends on its own when its first argument is 125: the value
/// `max`, and the stored turns less one. None for the other lines.
fn gie_side_packet(b: &Buff, holder: i64, spell: u32, line: &Effect) -> Option<BuffPacket> {
    (line.id == 788 && line.min == 125).then(|| BuffPacket {
        effect: 108,
        target: holder,
        fields: fields4(&line.max.to_string(), "", "").to_vec(),
        duration: i64::from(b.turns) - 1,
        spell,
    })
}

fn refused() -> Vec<ServerMessage> {
    vec![ServerMessage::ActionRefused]
}

/// An `Im<code>;<params>` message of the fight (the game's information line about the fight).
fn info(code: &str, params: String) -> ServerMessage {
    ServerMessage::Info { code: code.to_owned(), params: Some(params) }
}

/// The rooted state (spec 47 §10): a rooted fighter is not pushed nor pulled.
const ROOTED_STATE: i64 = 6;

/// The carrier state (spec 47 §11): the fighter that carries another. It is not checked by the swap.
const CARRIER_STATE: i64 = 3;

/// The effects of carrying (50) and throwing (51), spec 43 R12.
const CARRY_EFFECT: u32 = 50;
const THROW_EFFECT: u32 = 51;

/// The monsters the game never carries (effect 50): its static summons (spec 43 R12).
const STATIC_SUMMONS: [u32; 4] = [282, 556, 2750, 7000];

/// The carried state (spec 47 §11): the fighter carried by another. It is not tackled and it does not swap.
const CARRIED_STATE: i64 = 8;

/// The swap of cells between the caster and its target (effect 8, spec 47 §17).
const SWAP_EFFECT: u32 = 8;

/// The swap spells of spec 47 §17: 438 with an ally, 445 with a foe, 449 (the detour); a rooted target refuses them.
const SWAP_WITH_ALLY: u32 = 438;
const SWAP_WITH_FOE: u32 = 445;
const SWAP_DETOUR: u32 = 449;

/// Whether the fighter has every state the level needs and none of the states it forbids (spec 47 §8).
fn states_allow(f: &Fighter, l: &SpellLevel) -> bool {
    l.needed_states.iter().all(|s| f.states.contains_key(s))
        && !l.forbidden_states.iter().any(|s| f.states.contains_key(s))
}

/// Whether the sight from `from` to `to` is clear: the line of sight of `retro_game::sight` and no cell in between in
/// `blockers`.
fn sight_between(grid: &Grid, from: i32, to: i32, blockers: &[i32]) -> bool {
    sight::line_of_sight(grid, from, to)
        && sight::middle_cells(grid, from, to).into_iter().all(|c| !blockers.contains(&c))
}

/// A refused action. With its `Im` message (`code`, and the params after `;`), the game then sends the caster's
/// `GA;102` with `-0` AP instead of `GA;0` (spec 43, volta 4). Without a message, `GA;0`.
fn refusal(caster: i64, info: Option<(&str, String)>) -> Vec<ServerMessage> {
    let Some((code, params)) = info else { return refused() };
    let params = (!params.is_empty()).then_some(params);
    vec![
        ServerMessage::Info { code: code.to_owned(), params },
        ServerMessage::GameAction { action: None, kind: 102, fields: vec![caster.to_string(), format!("{caster},-0")] },
    ]
}

/// The spell 67: it needs a line of sight from the caster's neighbour cell in the direction of the target.
const SPELL_OF_THE_NEIGHBOUR_SIGHT: u32 = spells::SPELL_OF_THE_NEIGHBOUR_SIGHT;

/// The effect of a spell that is cast in a straight line (spec 44 §60): a spell with exactly one of them is a line spell.
const LINE_EFFECT: u32 = 6;

/// The direction checks of a launch from `from` to `cell` (spec 43, volta 3; spec 44 §62), in the game's order:
/// the spell `line_only` needs a diagonal (`Im1173`), and the spell 67 needs the sight from the caster's neighbour cell in
/// that direction (`Im1174`). Ours: a target off the four diagonals has no direction, so the spell 67 is not checked
/// there (spec 44 §62, pending). Returns the message code of the refusal.
fn direction_rules(grid: &Grid, from: i32, cell: i32, spell: u32, l: &SpellLevel) -> Result<(), &'static str> {
    let straight = sight::straight_direction(grid, from, cell);
    if l.line_only && straight.is_none() {
        return Err("1173");
    }
    if spell == SPELL_OF_THE_NEIGHBOUR_SIGHT {
        if let Some(d) = straight {
            let neighbour = grid.neighbor(from, d, true);
            if !sight::line_of_sight(grid, neighbour, cell) {
                return Err("1174");
            }
        }
    }
    Ok(())
}

/// `GA;105;<caster>;<target>,<armour>` when the target's armours took something off a hit (the game sends it before
/// the life change), nothing otherwise.
fn armour_message(caster: i64, target: i64, armour: i64, n: u32) -> Vec<ServerMessage> {
    if armour > 0 {
        vec![game(Some(n), FightAction::Armour { caster, target, amount: armour })]
    } else {
        Vec::new()
    }
}

impl Fight {
    /// The fight of the character `me` on `cell` against the group on `group_cell`, whose members are (monster, grade,
    /// level). `candidates` are the placement cells of the map. None when the group has no member or no cell is left.
    pub fn new(
        grid: &Grid,
        me: i64,
        cell: i32,
        group_cell: i32,
        hero: Hero,
        members: &[(u32, u8, Sheet)],
        candidates: &[i32],
    ) -> Option<Fight> {
        if members.is_empty() {
            return None;
        }
        let mut team0 = vec![cell];
        let others: Vec<i32> = candidates.iter().copied().filter(|&c| c != cell).collect();
        team0.extend(nearest(grid, cell, &others, PLACES_PER_TEAM - 1));
        let left: Vec<i32> = candidates.iter().copied().filter(|c| !team0.contains(c)).collect();
        let team1 = nearest(grid, group_cell, &left, PLACES_PER_TEAM);
        if team1.is_empty() {
            return None;
        }
        let mut fighters = vec![Fighter {
            id: me,
            team: 0,
            life: hero.life,
            max_life: hero.max_life,
            ap: hero.ap,
            max_ap: hero.ap,
            mp: hero.mp,
            max_mp: hero.mp,
            cell,
            spells: Vec::new(),
            stats: hero.stats.clone(),
            buffs: Vec::new(),
            summoner: None,
            clone: false,
            ia: 0,
            ia_state: IaState::default(),
            launched: Vec::new(),
            punishments: Vec::new(),
            states: BTreeMap::new(),
            template: None,
            carrying: None,
            carried_by: None,
        }];
        for (i, (monster, _, sheet)) in members.iter().take(team1.len()).enumerate() {
            fighters.push(Fighter {
                id: FIRST_MONSTER_ID - i as i64,
                team: 1,
                life: sheet.life,
                max_life: sheet.life,
                ap: sheet.ap,
                max_ap: sheet.ap,
                mp: sheet.mp,
                max_mp: sheet.mp,
                cell: team1[i],
                spells: sheet.spells.clone(),
                stats: FightStats::of_monster_grade(&sheet.resistances, sheet.characteristics, sheet.numbers),
                buffs: Vec::new(),
                summoner: None,
                clone: false,
                ia: sheet.ia,
                ia_state: IaState::default(),
                launched: Vec::new(),
                punishments: Vec::new(),
                states: BTreeMap::new(),
                template: Some(*monster),
                carrying: None,
                carried_by: None,
            });
        }
        // The character plays first; the monsters follow by initiative, highest first (the order of the group on a tie).
        let mut monsters: Vec<&Fighter> = fighters[1..].iter().collect();
        let initiative = |f: &Fighter| members[(-(f.id - FIRST_MONSTER_ID)) as usize].2.initiative;
        monsters.sort_by_key(|f| std::cmp::Reverse(initiative(f)));
        // Heroes have no initiative yet: they play first, as the one character did (`i64::MAX`).
        let monster_turns: Vec<(i64, i64)> = monsters.iter().map(|f| (f.id, initiative(f))).collect();
        let order = turn_order(&[(me, i64::MAX)], &monster_turns);
        let foes = members.iter().take(team1.len()).map(|(_, _, sheet)| (sheet.level, sheet.reward)).collect();
        let drops = members.iter().take(team1.len()).map(|(_, _, sheet)| sheet.drops.clone()).collect();
        let seed = roll(me as u64, u64::from(group_cell as u32));
        Some(Fight {
            heroes: vec![me],
            fighters,
            summon_sheets: BTreeMap::new(),
            hero_lines: BTreeMap::from([(me, hero.line.clone())]),
            monster_looks: members
                .iter()
                .take(team1.len())
                .enumerate()
                .map(|(i, (_, _, sheet))| (FIRST_MONSTER_ID - i as i64, sheet.look.clone()))
                .collect(),
            places: [team0, team1],
            started: false,
            order,
            current: 0,
            actions: 1,
            tackle_draws: 0,
            foes,
            drops,
            seed,
            prospects: vec![(me, hero.prospecting)],
            ready: Vec::new(),
            map: 0,
            group: None,
            away: BTreeMap::new(),
            away_since: None,
            disconnections: BTreeMap::new(),
            left: BTreeSet::new(),
            placement_since: None,
            turn_since: None,
        })
    }

    /// Adds the character `hero` to team 0 during the placement, on the first free cell of its team. It plays after the
    /// characters already in the fight (they have the same initiative). None when the fight started, the character is
    /// already in it, or no cell of the team is free.
    pub fn join_hero(&mut self, hero: i64, stats: Hero) -> Option<i32> {
        if self.started || self.heroes.contains(&hero) {
            return None;
        }
        let cell = self.places[0].iter().copied().find(|&c| !self.fighters.iter().any(|f| f.cell == c))?;
        let at = self.order.iter().take_while(|id| self.heroes.contains(id)).count();
        self.order.insert(at, hero);
        self.heroes.push(hero);
        self.fighters.push(Fighter {
            id: hero,
            team: 0,
            life: stats.life,
            max_life: stats.max_life,
            ap: stats.ap,
            max_ap: stats.ap,
            mp: stats.mp,
            max_mp: stats.mp,
            cell,
            spells: Vec::new(),
            stats: stats.stats.clone(),
            buffs: Vec::new(),
            summoner: None,
            clone: false,
            ia: 0,
            ia_state: IaState::default(),
            launched: Vec::new(),
            punishments: Vec::new(),
            states: BTreeMap::new(),
            template: None,
            carrying: None,
            carried_by: None,
        });
        self.prospects.push((hero, stats.prospecting));
        self.hero_lines.insert(hero, stats.line.clone());
        Some(cell)
    }

    /// True while the fighter `id` has life.
    pub fn is_alive(&self, id: i64) -> bool {
        self.alive(id)
    }

    /// `GJK`: the character joined the fight, in the placement phase.
    pub fn join(&self) -> ServerMessage {
        ServerMessage::FightJoined(FightJoin {
            state: 2,
            cancel_button: true,
            duel: false,
            spectator: false,
            time_ms: PLACEMENT_MS,
            kind: KIND_MONSTERS,
        })
    }

    /// `GP`: the placement cells of both teams, and the team of the character.
    pub fn places(&self) -> ServerMessage {
        let cells = |v: &[i32]| v.iter().map(|&c| CellId(c as u16)).collect();
        ServerMessage::FightPlaces(FightPlaces { teams: [cells(&self.places[0]), cells(&self.places[1])], my_team: 0 })
    }

    /// `GIC`: the cell of every fighter.
    pub fn positions(&self) -> ServerMessage {
        ServerMessage::FightCells(self.fighters.iter().map(|f| (f.id, CellId(f.cell as u16))).collect())
    }

    /// `GTM`: life, AP, MP and cell of every fighter; a fighter at 0 life is dead.
    pub fn states(&self) -> ServerMessage {
        ServerMessage::FighterStates(
            self.fighters
                .iter()
                .map(|f| {
                    if f.life <= 0 {
                        FighterTurnState::Dead(f.id)
                    } else {
                        FighterTurnState::Alive {
                            id: f.id,
                            life: f.life,
                            ap: f.ap,
                            mp: f.mp,
                            cell: (!is_hidden(f)).then_some(CellId(f.cell as u16)),
                            max_life: f.max_life,
                        }
                    }
                })
                .collect(),
        )
    }

    /// The states of every fighter, for a character that comes into a fight already started (spec 47 §12): the monsters'
    /// team first, then the characters', and for each state a `GA7;950` with `,1` naming the fighter as caster and
    /// target. Empty when no fighter has a state. Not sent yet: the server refuses a join into a started fight.
    pub fn resent_states(&self) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        for team in [1u8, 0] {
            for f in self.fighters.iter().filter(|f| f.team == team) {
                for &state in f.states.keys() {
                    out.push(game(Some(7), FightAction::State { caster: f.id, target: f.id, state, on: true }));
                }
            }
        }
        out
    }

    /// The buffs of the fighters for a character that comes back into the fight (spec 41 §8): the characters' first, then
    /// the monsters', each fighter's buffs in their order. A buff whose line the game sends again (788 with 125) is
    /// preceded by its `GIE108`, as at its application. A buff that lasts the whole fight is announced with 999 turns.
    pub fn resent_buffs(&self) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        for team in [0u8, 1] {
            for f in self.fighters.iter().filter(|f| f.team == team) {
                for b in &f.buffs {
                    if b.effect == REDUCTION_BUFF {
                        continue;
                    }
                    let line = b.on_hit.as_ref().or(b.over_time.as_ref());
                    if let Some(e) = line {
                        out.extend(gie_side_packet(b, f.id, b.spell, e).map(ServerMessage::FightBuff));
                    }
                    out.push(ServerMessage::FightBuff(BuffPacket {
                        effect: b.effect as i32,
                        target: f.id,
                        fields: gie_fields(b, b.spell, line).to_vec(),
                        duration: if b.turns < 0 { 999 } else { i64::from(b.turns) },
                        spell: b.spell,
                    }));
                }
            }
        }
        out
    }

    /// The packets of a character that comes back into this fight (spec 41 §8), after its map and before its sheet is
    /// placed by the caller. In the placement: the join, the fighters and the places. In a fight in progress: the join
    /// (state 3), the fighters, the start, the order of the turns, the turn of the fighter who plays, the states and the
    /// buffs. The character is no longer away: its count is taken off.
    pub fn rejoin(&mut self, hero: i64, now_ms: u64) -> Vec<ServerMessage> {
        self.away.remove(&hero);
        if self.away_since.is_some_and(|(id, _)| id == hero) {
            self.away_since = None;
        }
        if !self.started {
            return vec![self.join(), self.gm_packet(), self.places()];
        }
        const ACTIVE: i32 = 3;
        let mut out = vec![
            ServerMessage::FightJoined(FightJoin {
                state: ACTIVE,
                cancel_button: false,
                duel: false,
                spectator: false,
                time_ms: 0,
                kind: KIND_MONSTERS,
            }),
            self.gm_packet(),
            ServerMessage::FightStarted,
            ServerMessage::TurnOrder(self.order.clone()),
        ];
        if let Some(&id) = self.order.get(self.current) {
            out.push(ServerMessage::TurnStarted { id, time_ms: self.turn_time_left(now_ms) });
        }
        out.extend(self.resent_states());
        out.extend(self.resent_buffs());
        out
    }

    /// The player of the character `hero` is away (spec 41 §7): the character stays in the fight with its count at 20
    /// turns, and the others hear `Im1182` with its name and the count. When it is its turn, the turn passes at once, as
    /// the game does. Nothing for a character outside the fight, one already away, or a finished fight. From the sixth
    /// disconnection in the same fight on, the character leaves the fight instead (spec 41 §12), once it has started.
    pub fn disconnect(&mut self, hero: i64, name: &str, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        if self.outcome().is_some() || !self.heroes.contains(&hero) || self.away.contains_key(&hero) {
            return Vec::new();
        }
        let marks = self.disconnections.get(&hero).copied().unwrap_or(0);
        if self.started && marks >= ABANDON_AFTER {
            return self.leave(hero, grid, table);
        }
        self.disconnections.insert(hero, marks + 1);
        self.away.insert(hero, Away { turns: AWAY_TURNS, name: name.to_owned() });
        let mut out = vec![info("1182", format!("{name}~{AWAY_TURNS}"))];
        out.extend(self.pass(hero, grid, table));
        out
    }

    /// The character `hero` leaves the fight dead (spec 41 §11 and §12): its life goes to zero, its summons die with it,
    /// and its count is taken off. When it was its turn, the turn passes; otherwise the others get the states, where the
    /// death shows. It is no longer in the fight for a reconnection (see [`Fight::has_left`]).
    pub fn leave(&mut self, hero: i64, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        if !self.heroes.contains(&hero) || self.left.contains(&hero) {
            return Vec::new();
        }
        let was_its_turn = self.is_my_turn(hero);
        self.away.remove(&hero);
        if self.away_since.is_some_and(|(id, _)| id == hero) {
            self.away_since = None;
        }
        self.left.insert(hero);
        if let Some(f) = self.fighter_mut(hero) {
            f.life = 0;
        }
        self.kill_summons(hero);
        if was_its_turn {
            return self.pass(hero, grid, table);
        }
        vec![self.states()]
    }

    /// The away fighter whose count is at zero leaves the fight (spec 41 §11): the fighter whose turn it is.
    pub fn leave_away(&mut self, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        match self.order.get(self.current).copied() {
            Some(hero) => self.leave(hero, grid, table),
            None => Vec::new(),
        }
    }

    /// True when the character `hero` left this fight dead (see [`Fight::leave`]).
    pub fn has_left(&self, hero: i64) -> bool {
        self.left.contains(&hero)
    }

    /// The clock of the fight at `now_ms` (spec 41 §7). The turn of an away fighter that the clock sees start counts one
    /// off, and `Im0162` tells what is left. When the count reaches zero, the fighter leaves the fight (`gone`, spec 41
    /// §11), with no message. Its turn passes by itself once `TURN_LIMIT_MS` has gone by (`due`), and the caller then
    /// calls [`Fight::pass_away`].
    pub fn away_clock(&mut self, now_ms: u64) -> AwayTick {
        let live = self.started && self.outcome().is_none();
        let away_turn =
            if live { self.order.get(self.current).copied().filter(|id| self.away.contains_key(id)) } else { None };
        let Some(id) = away_turn else {
            self.away_since = None;
            return AwayTick::default();
        };
        if let Some((since_id, since)) = self.away_since {
            if since_id == id {
                return AwayTick { due: now_ms.saturating_sub(since) >= TURN_LIMIT_MS, ..AwayTick::default() };
            }
        }
        self.away_since = Some((id, now_ms));
        let Some(away) = self.away.get_mut(&id) else {
            return AwayTick::default();
        };
        away.turns = (away.turns - 1).max(0);
        if away.turns == 0 {
            return AwayTick { gone: true, ..AwayTick::default() };
        }
        AwayTick { messages: vec![info("0162", format!("{}~{}", away.name, away.turns))], ..AwayTick::default() }
    }

    /// Passes the turn of the away fighter whose time is up (see [`Fight::away_clock`]), and plays the turns after it.
    pub fn pass_away(&mut self, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        let Some(id) = self.order.get(self.current).copied() else {
            return Vec::new();
        };
        self.away_since = None;
        self.pass(id, grid, table)
    }

    /// `Gp<cell>`: the character moves to a free cell of its team during the placement. Anything else is ignored (None).
    pub fn place(&mut self, hero: i64, cell: i32) -> Option<ServerMessage> {
        if self.started || !self.heroes.contains(&hero) || !self.places[0].contains(&cell) {
            return None;
        }
        if self.fighters.iter().any(|f| f.id != hero && f.cell == cell) {
            return None;
        }
        let me = self.fighters.iter_mut().find(|f| f.id == hero)?;
        me.cell = cell;
        Some(ServerMessage::FightCells(vec![(hero, CellId(cell as u16))]))
    }

    /// `GR1` / `GR0`: the character is (not) ready. Ready starts the fight: the answers are the ready state, the
    /// positions, `GS`, the turn order, the states and the first turn (`GTS`). Not ready answers the ready state only;
    /// after the start nothing is answered.
    pub fn set_ready(&mut self, hero: i64, ready: bool) -> Vec<ServerMessage> {
        if self.started || !self.heroes.contains(&hero) {
            return Vec::new();
        }
        let mut messages = vec![ServerMessage::FighterReady { ready, id: hero }];
        if !ready {
            self.ready.retain(|&h| h != hero);
            return messages;
        }
        if !self.ready.contains(&hero) {
            self.ready.push(hero);
        }
        // several characters: the fight starts when the last of them is ready (our rule, spec 41 §4z)
        if !self.heroes.iter().all(|h| self.ready.contains(h)) {
            return messages;
        }
        messages.extend(self.start_messages());
        messages
    }

    /// Starts the fight: the positions, `GS`, the turn order, the states and the first turn (`GTS`). Used when every
    /// character is ready and when the placement time is up (spec 41 §19).
    fn start_messages(&mut self) -> Vec<ServerMessage> {
        self.started = true;
        let mut messages =
            vec![self.positions(), ServerMessage::FightStarted, ServerMessage::TurnOrder(self.order.clone())];
        messages.push(self.states());
        if let Some(first) = self.order.first() {
            messages.push(ServerMessage::TurnStarted { id: *first, time_ms: TURN_MS });
        }
        messages
    }

    /// Notes when the placement began, at `now_ms` (spec 41 §19): the fight was just created.
    pub fn start_placement(&mut self, now_ms: u64) {
        self.placement_since = Some(now_ms);
    }

    /// True when the placement time is up at `now_ms` and the fight has not started (spec 41 §19).
    pub fn placement_over(&self, now_ms: u64) -> bool {
        !self.started && self.placement_since.is_some_and(|since| now_ms.saturating_sub(since) >= PLACEMENT_MS as u64)
    }

    /// The fight starts by itself when its placement time is up (spec 41 §19); nothing once it has started.
    pub fn start_on_time(&mut self) -> Vec<ServerMessage> {
        if self.started {
            return Vec::new();
        }
        self.start_messages()
    }

    /// Notes at `now_ms` the start of the turn of the fighter who plays, when the clock has not seen it yet (spec 41 §18).
    /// Nothing before the fight starts or after it ends.
    pub fn mark_clock(&mut self, now_ms: u64) {
        if !self.started || self.outcome().is_some() {
            self.turn_since = None;
            return;
        }
        let Some(&id) = self.order.get(self.current) else {
            return;
        };
        if !matches!(self.turn_since, Some((marked, _)) if marked == id) {
            self.turn_since = Some((id, now_ms));
        }
    }

    /// The fighter who plays has had its turn time, and the limit of the turn is up at `now_ms` (spec 41 §18): its turn
    /// passes by itself (see [`Fight::pass_on_time`]).
    pub fn turn_over(&self, now_ms: u64) -> bool {
        self.turn_running(now_ms).is_some_and(|elapsed| elapsed >= TURN_LIMIT_MS)
            && self.turn_since.is_some_and(|(id, _)| !self.away.contains_key(&id))
    }

    /// The time the turn of the fighter who plays has left at `now_ms`, in milliseconds (spec 41 §18, item 4); the full
    /// turn time when the clock has not marked the turn yet.
    pub fn turn_time_left(&self, now_ms: u64) -> i64 {
        match self.turn_running(now_ms) {
            Some(elapsed) => (TURN_MS - elapsed.min(TURN_MS as u64) as i64).max(0),
            None => TURN_MS,
        }
    }

    /// True when the turn of `hero` has run its turn time at `now_ms`: its action then ends the turn in place of the
    /// action (spec 41 §18, item 3).
    pub fn turn_expired(&self, hero: i64, now_ms: u64) -> bool {
        self.is_my_turn(hero) && self.turn_running(now_ms).is_some_and(|elapsed| elapsed >= TURN_MS as u64)
    }

    /// Milliseconds since the turn of the fighter who plays began, when the clock marked it (spec 41 §18).
    fn turn_running(&self, now_ms: u64) -> Option<u64> {
        let (marked, since) = self.turn_since?;
        (self.started && self.outcome().is_none() && self.order.get(self.current) == Some(&marked))
            .then(|| now_ms.saturating_sub(since))
    }

    /// Passes the turn of the fighter who plays because its time is up (see [`Fight::turn_over`]); the others play as
    /// after any pass.
    pub fn pass_on_time(&mut self, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        match self.order.get(self.current).copied() {
            Some(id) => self.pass(id, grid, table),
            None => Vec::new(),
        }
    }

    /// Cell of every fighter by id.
    pub fn cells(&self) -> BTreeMap<i64, i32> {
        self.fighters.iter().map(|f| (f.id, f.cell)).collect()
    }

    /// Cell of the fighter `id` (-1 when there is none).
    pub fn cell_of(&self, id: i64) -> i32 {
        self.fighters.iter().find(|f| f.id == id).map_or(-1, |f| f.cell)
    }

    /// Life of the character `hero` now (what it keeps after the fight).
    pub fn hero_life(&self, hero: i64) -> i64 {
        self.fighters
            .iter()
            .find(|f| f.id == hero)
            .map_or(0, |f| f.life - f.buffs.iter().filter(|b| b.effect == VITALITY_BUFF).map(|b| b.value).sum::<i64>())
    }

    /// Kills the summons of `owner`: a summon dies with its summoner, without a turn of its own; the summoner does not die
    /// with its summons (rule of the game, confirmed by the author on 25/11).
    fn kill_summons(&mut self, owner: i64) {
        for f in self.fighters.iter_mut().filter(|f| f.summoner == Some(owner)) {
            f.life = 0;
        }
    }

    /// Gives the fight the sheets its summons may take (the monsters' sheets of the table).
    pub fn with_summon_sheets(mut self, sheets: BTreeMap<(u32, u8), Sheet>) -> Fight {
        self.summon_sheets = sheets;
        self
    }

    /// How many summons `owner` may have alive: its effect 182 with its buffs of 182. A character has 1 as base (`Stats`
    /// base values); a monster has the 182 of its grade (the fourth number of the grade), which
    /// comes in its fight numbers when the table has it; without it, 0: the monster does not summon (spec 44, pending
    /// the generator).
    fn summon_limit(&self, owner: i64) -> i64 {
        let Some(f) = self.fighters.iter().find(|f| f.id == owner) else { return 0 };
        let base = if self.heroes.contains(&owner) { 1 } else { f.stats.get(182) };
        base + f.buffs.iter().filter(|b| b.effect == 182).map(|b| b.value).sum::<i64>()
    }

    /// Effect 181, a summon (spec 43, group 4h): on a cell with no living fighter, while the caster has fewer summons
    /// alive than its limit, a monster drawn from the first argument (a `:` list or one value) at a grade drawn from the
    /// second; a grade the monster has no sheet for is replaced by one of its grades, drawn. No monster: nothing.
    fn summon_effect(&mut self, caster: i64, e: &Effect, cell: i32, seed: u64) -> Vec<ServerMessage> {
        let occupied = self.fighters.iter().any(|f| f.life > 0 && f.cell == cell);
        let alive =
            self.fighters.iter().filter(|f| f.summoner == Some(caster) && f.life > 0 && !f.clone).count() as i64;
        if occupied || alive >= self.summon_limit(caster) {
            return Vec::new();
        }
        let monsters = if e.min_list.is_empty() { vec![e.min] } else { e.min_list.clone() };
        let grades = if e.max_list.is_empty() { vec![e.max] } else { e.max_list.clone() };
        let Some(monster) = spells::pick(&monsters, seed).and_then(|m| u32::try_from(m).ok()) else {
            return Vec::new();
        };
        let drawn = spells::pick(&grades, seed.rotate_left(17)).and_then(|g| u8::try_from(g).ok());
        let grade = match drawn.filter(|g| self.summon_sheets.contains_key(&(monster, *g))) {
            Some(grade) => grade,
            None => {
                let own: Vec<i64> =
                    self.summon_sheets.keys().filter(|k| k.0 == monster).map(|k| i64::from(k.1)).collect();
                match spells::pick(&own, seed).and_then(|g| u8::try_from(g).ok()) {
                    Some(grade) => grade,
                    None => return Vec::new(),
                }
            }
        };
        let Some(sheet) = self.summon_sheets.get(&(monster, grade)).cloned() else {
            return Vec::new();
        };
        match self.summon(caster, &sheet, cell) {
            Some(id) => {
                if let Some(f) = self.fighter_mut(id) {
                    f.template = Some(monster);
                }
                self.summon_messages(caster, id, &sheet)
            }
            None => Vec::new(),
        }
    }

    /// Adds a summon of `owner` built from `sheet` on `cell` (spec 43 group 4g): same team as its
    /// summoner, its id below the monsters' ids, right after its summoner in the turn order, played like a monster
    /// (`monster_turn`) against the other team. Returns its id, or None when the cell is taken or the owner is unknown.
    pub fn summon(&mut self, owner: i64, sheet: &Sheet, cell: i32) -> Option<i64> {
        let team = self.fighters.iter().find(|f| f.id == owner)?.team;
        if self.fighters.iter().any(|f| f.life > 0 && f.cell == cell) {
            return None;
        }
        let id = self.fighters.iter().map(|f| f.id).min().unwrap_or(FIRST_MONSTER_ID).min(FIRST_MONSTER_ID) - 1;
        self.fighters.push(Fighter {
            id,
            team,
            life: sheet.life,
            max_life: sheet.life,
            ap: sheet.ap,
            max_ap: sheet.ap,
            mp: sheet.mp,
            max_mp: sheet.mp,
            cell,
            spells: sheet.spells.clone(),
            stats: FightStats::of_monster_grade(&sheet.resistances, sheet.characteristics, sheet.numbers),
            buffs: Vec::new(),
            summoner: Some(owner),
            clone: false,
            ia: sheet.ia,
            ia_state: IaState::default(),
            launched: Vec::new(),
            punishments: Vec::new(),
            states: BTreeMap::new(),
            template: None,
            carrying: None,
            carried_by: None,
        });
        let at = self.order.iter().position(|&o| o == owner)?;
        self.order.insert(at + 1, id);
        if at < self.current {
            self.current += 1;
        }
        Some(id)
    }

    /// Effect 180, the clone of a character (spec 43 R7-J2): on a cell with no living
    /// fighter, a copy of the character `caster` with its full life, its PA and PM, its characteristics and no spell,
    /// in its team, right after it in the turn order. It does not count in the limit of effect 181 and dies with its
    /// summoner. Returns its id, or None when the caster is not a character, the cell is taken or the caster is unknown.
    /// Its message (`GA;180`) waits for the character's fighter line (R7-J1).
    pub fn clone_hero(&mut self, caster: i64, cell: i32) -> Option<i64> {
        if !self.heroes.contains(&caster) || self.fighters.iter().any(|f| f.life > 0 && f.cell == cell) {
            return None;
        }
        let me = self.fighters.iter().find(|f| f.id == caster)?;
        let (team, max_life, max_ap, max_mp, stats) = (me.team, me.max_life, me.max_ap, me.max_mp, me.stats.clone());
        let id = self.fighters.iter().map(|f| f.id).min().unwrap_or(FIRST_MONSTER_ID).min(FIRST_MONSTER_ID) - 1;
        self.fighters.push(Fighter {
            id,
            team,
            life: max_life,
            max_life,
            ap: max_ap,
            max_ap,
            mp: max_mp,
            max_mp,
            cell,
            spells: Vec::new(),
            stats,
            buffs: Vec::new(),
            summoner: Some(caster),
            clone: true,
            ia: 0,
            ia_state: IaState::default(),
            launched: Vec::new(),
            punishments: Vec::new(),
            states: BTreeMap::new(),
            template: None,
            carrying: None,
            carried_by: None,
        });
        let at = self.order.iter().position(|&o| o == caster)?;
        self.order.insert(at + 1, id);
        if at < self.current {
            self.current += 1;
        }
        if let Some(line) = self.hero_lines.get(&caster).cloned() {
            self.hero_lines.insert(id, line);
        }
        Some(id)
    }

    /// The two messages of a character's clone (effect 180, spec 43 R8-O3): `GA;180` with the caster, then the clone's
    /// `+` line (the character's line, without `GM|`), then `GA;999` with the new turn order.
    /// Empty when `id` is not a clone of this fight or has no line.
    pub fn clone_messages(&self, caster: i64, id: i64) -> Vec<ServerMessage> {
        let Some(f) = self.fighters.iter().find(|f| f.id == id && f.clone) else {
            return Vec::new();
        };
        let Some(hero) = self.hero_lines.get(&id) else {
            return Vec::new();
        };
        let line = HeroLine { cell: f.cell, id, team: f.team, life: f.max_life, ..hero.clone() };
        let turn_order = ServerMessage::TurnOrder(self.order.clone()).write();
        vec![
            ServerMessage::GameAction {
                action: None,
                kind: 180,
                fields: vec![caster.to_string(), write_hero_line(&line, '+', false)],
            },
            ServerMessage::GameAction { action: None, kind: 999, fields: vec![caster.to_string(), turn_order] },
        ]
    }

    /// The two messages of a summon (spec 43, group 4h), as `ServerMessage`s: `GA;181` with the summon's actor body (the
    /// fight's `+` line of a monster summon, without `GM|`: cell, 1, 0, id, monster, -2,
    /// figure^size, grade, colors, `0,0,0,0`, life, PA, PM, team), then `GA;999` with the new turn order. Both carry the
    /// summoner. Empty when `id` is not a fighter of this fight. The layout is ours, not checked against the client.
    pub fn summon_messages(&self, owner: i64, id: i64, sheet: &Sheet) -> Vec<ServerMessage> {
        let Some(f) = self.fighters.iter().find(|f| f.id == id) else {
            return Vec::new();
        };
        let body = monster_line(f, &sheet.look);
        let turn_order = ServerMessage::TurnOrder(self.order.clone()).write();
        vec![
            ServerMessage::GameAction { action: None, kind: 181, fields: vec![owner.to_string(), body] },
            ServerMessage::GameAction { action: None, kind: 999, fields: vec![owner.to_string(), turn_order] },
        ]
    }

    /// `GM|+...|+...`: the `+` line of every fighter with life, in the order of their cells (the game walks the
    /// cells of the map). A character's line carries its cell, id, team and life now;
    /// a monster's is the summon's line (`monster_line`). Spec 43, R8-O2.
    pub fn gm_packet(&self) -> ServerMessage {
        let mut alive: Vec<&Fighter> = self.fighters.iter().filter(|f| f.life > 0).collect();
        alive.sort_by_key(|f| f.cell);
        let lines = alive
            .into_iter()
            .filter_map(|f| {
                if let Some(hero) = self.hero_lines.get(&f.id) {
                    let line = HeroLine { cell: f.cell, id: f.id, team: f.team, life: f.life, ..hero.clone() };
                    Some(write_hero_line(&line, '+', false))
                } else {
                    self.monster_looks.get(&f.id).map(|look| monster_line(f, look))
                }
            })
            .map(retro_protocol::map::ActorChange::Raw)
            .collect();
        ServerMessage::MapActors(lines)
    }

    /// True while the fighter `id` has life.
    fn alive(&self, id: i64) -> bool {
        self.fighters.iter().any(|f| f.id == id && f.life > 0)
    }

    /// The team that won (0 the character's, 1 the monsters'), None while both teams have a fighter alive.
    pub fn outcome(&self) -> Option<u8> {
        let alive = |team: u8| self.fighters.iter().any(|f| f.team == team && f.life > 0 && f.summoner.is_none());
        if !alive(0) {
            Some(1)
        } else if !alive(1) {
            Some(0)
        } else {
            None
        }
    }

    /// What the character wins when its team beat the group, at `level` (zero otherwise). Our reading of the game
    /// share (read only): for one character alone, experience = (1 + wisdom/100) * (1 + 0.6) *
    /// group factor * the sum of the experience of the group, where wisdom = level / 2 (no wisdom stat yet), the group
    /// factor is 1 when the highest level is under three times the lowest and the inverse of the ratio otherwise (at
    /// most 1), and 0.6 is the share of a single winner. Kamas: one roll per monster in its range (a conferir: the
    /// game's bonus is taken as 1).
    pub fn gain(&self, hero: i64, level: u32) -> Gain {
        self.gains(&[(hero, level)]).pop().unwrap_or_default()
    }

    /// What each winner gets when team 0 beat the group: `winners` are (character id, level) and the answer is in the same
    /// order. The experience is the share of [`share_xp`] (the group's experience split between the winners, with the
    /// losers' levels as the rapport); the kamas are one roll per monster in its range, from the character's id. Nothing
    /// unless team 0 won.
    pub fn gains(&self, winners: &[(i64, u32)]) -> Vec<Gain> {
        if self.outcome() != Some(0) || self.foes.is_empty() {
            return vec![Gain::default(); winners.len()];
        }
        let group: u64 = self.foes.iter().map(|(_, reward)| reward.xp).sum();
        let lowest = self.foes.iter().map(|(l, _)| *l).min().unwrap_or(1).max(1);
        let highest = self.foes.iter().map(|(l, _)| *l).max().unwrap_or(1).max(1);
        let ratio = f64::from(highest) / f64::from(lowest);
        let group_factor = if ratio < 3.0 { 1.0 } else { (1.0 / ratio).clamp(0.0, 1.0) };
        let levels: Vec<u32> = winners.iter().map(|(_, level)| *level).collect();
        let losers_levels: u32 = self.foes.iter().map(|(l, _)| *l).sum();
        let xp = share_xp(group, group_factor, &levels, losers_levels);
        winners
            .iter()
            .zip(xp)
            .map(|(&(hero, _), xp)| {
                let seed = hero as u64;
                let kamas = self
                    .foes
                    .iter()
                    .enumerate()
                    .map(|(i, (_, reward))| {
                        let span = u64::from(reward.kamas_max - reward.kamas_min) + 1;
                        u64::from(reward.kamas_min) + roll(seed, i as u64) % span
                    })
                    .sum();
                Gain { xp, kamas }
            })
            .collect()
    }

    /// The items the won fight gives, as (model, quantity) in model order. Our reading of the game drop
    /// and its roll, read only: each monster of the group rolls, for each of its drops, a chance of its grade times
    /// `max(prospection, 100) / 100`, and the drop comes when the roll is under it (roll in thousandths of a percent, from
    /// the seed of the fight). Only the drops with action -1 or -2 are rolled (the others need a job or a condition); a
    /// drop whose ceil is over the prospection is not rolled; a drop with action -2 comes once per fight.
    pub fn items_won(&self) -> Vec<(u32, u32)> {
        self.heroes.first().map_or_else(Vec::new, |&hero| self.items_for(hero))
    }

    /// The items the character `hero` gets from the won fight, with its own prospection (see `items_won`). The first
    /// character of the fight rolls with the seed of the fight; the others with a seed of their own.
    pub fn items_for(&self, hero: i64) -> Vec<(u32, u32)> {
        if self.outcome() != Some(0) {
            return Vec::new();
        }
        let prospecting = self.prospects.iter().find(|(id, _)| *id == hero).map_or(0, |(_, p)| *p);
        let seed = if self.heroes.first() == Some(&hero) { self.seed } else { roll(self.seed, hero as u64) };
        let factor = u64::try_from(prospecting.max(100)).unwrap_or(100);
        let mut won: BTreeMap<u32, u32> = BTreeMap::new();
        let mut once: Vec<u32> = Vec::new();
        let mut index = 0u64;
        for rules in &self.drops {
            for rule in rules {
                if !matches!(rule.action, -1 | -2) || i64::from(rule.ceil) > prospecting || once.contains(&rule.model) {
                    continue;
                }
                let jet = roll(seed, index) % 100_000;
                index += 1;
                let chance = u64::from(rule.chance) * factor / 100;
                if jet < chance {
                    *won.entry(rule.model).or_default() += 1;
                    if rule.action == -2 {
                        once.push(rule.model);
                    }
                }
            }
        }
        won.into_iter().collect()
    }

    /// The end of the fight (`GE`, the game layout read in `retro_protocol::fight::read_fight_end`): the header
    /// `<time>|<character>|0|`, then one entry for the character, `2;<id>;<name>;<level>;<figure>;<dead 1/0>;<xp min>;
    /// <xp>;<xp max>;<xp won>;;;<items>;<kamas won>|` (guild and mount experience are empty; the items are `model~quantity`
    /// separated by `,`). Time is our value: 1 s per action sequence. `who` is the character after the gain (its
    /// experience bar is the one of the level it has). `items` are the ones the character got (see `items_won`).
    pub fn end_for(&self, me: i64, endings: &[Ending]) -> ServerMessage {
        let duration = i64::from(self.actions) * 1000;
        let entries: String = endings
            .iter()
            .map(|e| {
                let dead = u8::from(!self.alive(e.hero));
                let items =
                    e.items.iter().map(|(model, quantity)| format!("{model}~{quantity}")).collect::<Vec<_>>().join(",");
                let who = &e.who;
                format!(
                    "2;{id};{name};{level};{figure};{dead};{min};{xp};{max};{won};;;{items};{kamas}|",
                    id = e.hero,
                    name = who.name,
                    level = who.level,
                    figure = who.figure,
                    min = who.xp_min,
                    xp = who.xp,
                    max = who.xp_max,
                    won = e.gain.xp,
                    kamas = e.gain.kamas,
                )
            })
            .collect();
        ServerMessage::FightEnded { duration_ms: Some(duration), raw: format!("{duration}|{me}|0|{entries}") }
    }

    /// True when it is the character's turn in a fight that goes on.
    fn is_my_turn(&self, hero: i64) -> bool {
        self.started && self.outcome().is_none() && self.order.get(self.current) == Some(&hero)
    }

    fn next_action(&mut self) -> u32 {
        let n = self.actions;
        self.actions += 1;
        n
    }

    fn fighter_mut(&mut self, id: i64) -> Option<&mut Fighter> {
        self.fighters.iter_mut().find(|f| f.id == id)
    }

    /// Cells taken by the living fighters, except `skip` (the one walking) and `keep` (the target).
    fn occupied(&self, skip: i64, keep: i64) -> HashSet<i32> {
        self.fighters.iter().filter(|f| f.life > 0 && f.id != skip && f.id != keep).map(|f| f.cell).collect()
    }

    /// `GA001<path>` of the character in its turn: the path must be walked in the fight directions, reach no cell with
    /// another fighter, and cost no more MP than the character has. Answered with the walk (`GA<n>;1`) and the MP spent
    /// (`GA;129`); the end of the walk is confirmed by the client (`GKK`). Refused with `GA;0` otherwise. A walk that
    /// leaves the cell next to foes first meets their tackle (spec 47 §16), which can cut it without `GA;0`.
    pub fn walk(&mut self, hero: i64, grid: &Grid, path: &MovePath) -> Vec<ServerMessage> {
        if !self.is_my_turn(hero) || path.0.is_empty() {
            return refused();
        }
        let from = self.cell_of(hero);
        if let Some(cut) = self.tackle_on_leaving(hero, grid, from) {
            return cut;
        }
        let Some(cells) = expand(grid, from, path, true) else { return refused() };
        let Some(&last) = cells.last() else { return refused() };
        let mp = self.fighters.iter().find(|f| f.id == hero).map_or(0, |f| f.mp);
        let spent = cells.len() as i64;
        let occupied = self.occupied(hero, hero);
        if spent > mp || last == from || cells.iter().any(|c| occupied.contains(c) || !grid.walkable(*c, true)) {
            return refused();
        }
        let me = hero;
        let breaks = self.leave_carrier(me);
        if let Some(f) = self.fighter_mut(me) {
            f.cell = last;
            f.mp -= spent;
        }
        self.drag_carried(me, last);
        let action = self.next_action();
        let notice = MovePath::read(&format!("a{}{path}", encode_cell(CellId(from as u16)))).unwrap_or_default();
        let mut out = vec![ServerMessage::Movement { action, actor: me, path: notice }];
        out.extend(breaks);
        out.push(game(None, FightAction::Mp { target: me, delta: -spent }));
        out
    }

    /// Whether fighter `id` has `state` (spec 47): a state kept with any number of turns.
    fn fighter_has_state(&self, id: i64, state: i64) -> bool {
        self.fighters.iter().any(|f| f.id == id && f.states.contains_key(&state))
    }

    /// The tackle of a walk that leaves `from` (spec 47 §16). The walker is drawn against each living foe on the diagonal
    /// cells of `from`, in the order `b`, `d`, `f`, `h`; a rooted walker is not checked, and a rooted or carried foe is
    /// skipped (no draw). A draw from 0 to 99 above the chance ([`formulas::tackle_chance`]) cuts the walk, and that is
    /// the answer: the messages of [`Fight::tackled`]. None when no foe tackles.
    fn tackle_on_leaving(&mut self, hero: i64, grid: &Grid, from: i32) -> Option<Vec<ServerMessage>> {
        if self.fighter_has_state(hero, ROOTED_STATE) {
            return None;
        }
        let team = self.fighters.iter().find(|f| f.id == hero)?.team;
        let foes = self.enemy_fighter_around(grid, from, team, false).unwrap_or_default();
        let agility = self.total_stats(hero).effect(crate::items::effect::AGILITY);
        for foe in foes {
            if self.fighter_has_state(foe, ROOTED_STATE) || self.fighter_has_state(foe, CARRIED_STATE) {
                continue;
            }
            let foe_agility = self.total_stats(foe).effect(crate::items::effect::AGILITY);
            let chance = formulas::tackle_chance(agility, foe_agility);
            let draw = (roll(self.next_tackle_seed(), 0) % 100) as i64;
            if draw > chance {
                return Some(self.tackled(hero, chance));
            }
        }
        None
    }

    /// The seed of the next tackle draw: the fight's seed, the action number and the tackle draw count (spec 47 §21). The
    /// count goes up on every call, so a second draw on the same action number is another draw.
    fn next_tackle_seed(&mut self) -> u64 {
        let seed = self.seed ^ TACKLE_SALT ^ u64::from(self.actions) ^ (u64::from(self.tackle_draws) << 32);
        self.tackle_draws += 1;
        seed
    }

    /// The cut of a walk by a tackle that works (spec 47 §16), as the game sends it: `GA;104` (the tackle), then the MP of
    /// the walker goes to 0 with `GA;129` (the MP it had, none below 0), then its AP loses the chance's share of the AP it
    /// has, `AP × chance / 100` with the division that cuts towards zero, taken without sign, with `GA;102`. The AP is not
    /// floored at 0, as the game does.
    fn tackled(&mut self, hero: i64, chance: i64) -> Vec<ServerMessage> {
        let Some(f) = self.fighter_mut(hero) else { return Vec::new() };
        let mp_lost = f.mp.max(0);
        let ap_lost = (f.ap * chance / 100).abs();
        f.mp = 0;
        f.ap -= ap_lost;
        let packet = |kind: i32, text: String| ServerMessage::GameAction {
            action: None,
            kind,
            fields: vec![hero.to_string(), text],
        };
        vec![
            ServerMessage::GameAction { action: None, kind: 104, fields: vec![hero.to_string(), String::new()] },
            packet(129, format!("{hero},-{mp_lost}")),
            packet(102, format!("{hero},-{ap_lost}")),
        ]
    }

    /// The swap of cells of effect 8 (spec 47 §17): `caster` and `target` trade cells. Refused, with nothing sent, for a
    /// target that has the carrier (3) or carried (8) state, and for a caster or a target that is linked to another
    /// fighter by a carry (spec 47 §27); for the rooted target (6) with 438, 445 and 449; for the other team
    /// with 438, and for the same team with 445. Otherwise two `GA;4` packets go out: the target first, to the caster's
    /// old cell, then the caster, to the target's old cell.
    fn swap(&mut self, caster: i64, target: i64, spell: u32) -> Vec<ServerMessage> {
        let (Some(c), Some(t)) =
            (self.fighters.iter().find(|f| f.id == caster), self.fighters.iter().find(|f| f.id == target))
        else {
            return Vec::new();
        };
        let rooted = t.states.contains_key(&ROOTED_STATE);
        // the game refuses by the link of either fighter (spec 47 §27, rule 4), and by the two states of the target
        let linked = |f: &Fighter| f.carrying.is_some() || f.carried_by.is_some();
        let refused = t.states.contains_key(&CARRIER_STATE)
            || t.states.contains_key(&CARRIED_STATE)
            || linked(c)
            || linked(t)
            || match spell {
                SWAP_WITH_ALLY => rooted || t.team != c.team,
                SWAP_WITH_FOE => rooted || t.team == c.team,
                SWAP_DETOUR => rooted,
                _ => false,
            };
        if refused {
            return Vec::new();
        }
        let (old_caster, old_target) = (c.cell, t.cell);
        for f in self.fighters.iter_mut() {
            if f.id == caster {
                f.cell = old_target;
            } else if f.id == target {
                f.cell = old_caster;
            }
        }
        vec![
            game(None, FightAction::Displace { kind: 4, actor: caster, target, cell: CellId(old_caster as u16) }),
            game(
                None,
                FightAction::Displace { kind: 4, actor: caster, target: caster, cell: CellId(old_target as u16) },
            ),
        ]
    }

    /// `Gt`: the character passes its turn. The others play in their order and the next turn of the character starts.
    pub fn pass(&mut self, hero: i64, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        if !self.is_my_turn(hero) {
            return Vec::new();
        }
        let mut out = self.end_turn_buffs(hero);
        out.push(ServerMessage::TurnFinished(hero));
        self.next_turn(grid, table, &mut out);
        out
    }

    /// `GA300<spell>;<cell>` of the character in its turn: the cell must be a cell of the map at a distance the spell
    /// reaches. Any cell will do, empty or not: the effects choose whom they hit ([`Fight::apply_spell`]). The spell must be
    /// one the character knows (`known`, its starting spells) with a level in `table`, and the character must have its AP.
    /// Costs the AP, then applies the effects of the level in their order. With an empty `table` (no spell folder), our
    /// values apply: [`SPELL_AP`], a range of 1 to [`SPELL_RANGE`], [`SPELL_DAMAGE`] life, and the spell is not checked.
    /// The sight from `caster` to `cell` (spec 43, launch rules): the line of sight of `retro_game::sight`, and no living
    /// fighter on a cell in between (the caster's and the target's cells do not count).
    fn sight_clear(&self, grid: &Grid, caster: i64, cell: i32) -> bool {
        self.sight_clear_from(grid, caster, self.cell_of(caster), cell)
    }

    /// The same sight, from `from` (where the caster stands or will stand); the caster itself does not block it.
    fn sight_clear_from(&self, grid: &Grid, caster: i64, from: i32, cell: i32) -> bool {
        let blockers: Vec<i32> =
            self.fighters.iter().filter(|f| f.life > 0 && f.id != caster).map(|f| f.cell).collect();
        sight_between(grid, from, cell, &blockers)
    }

    /// Whether `caster` standing on `from` reaches `cell` with `l` (spec 43, volta 3 rules): the distance is in its range
    /// and, when the level needs sight, the sight is clear.
    fn reach_ok(&self, grid: &Grid, caster: i64, from: i32, cell: i32, l: &SpellLevel) -> bool {
        let (min, max) = self.spell_range(caster, l);
        (min..=max).contains(&grid.distance(from, cell))
            && (!l.line_of_sight || self.sight_clear_from(grid, caster, from, cell))
    }

    /// Whether monster `caster` may launch the level `l` now, at `cell` (or at no cell): AP, wait, per turn and per target
    /// (spec 43, volta 4). The per-target count needs the fighter on `cell`.
    fn monster_may_launch(&self, caster: i64, spell: u32, l: &SpellLevel, cell: Option<i32>) -> bool {
        let Some(f) = self.fighters.iter().find(|f| f.id == caster) else { return false };
        if f.ap < l.ap || !states_allow(f, l) || self.on_cooldown(caster, spell) {
            return false;
        }
        let casts = self.launches(caster, spell);
        if l.per_turn > 0 && casts.len() >= l.per_turn as usize {
            return false;
        }
        let target =
            cell.and_then(|c| self.fighters.iter().find(|f| f.life > 0 && f.cell == c && f.carried_by.is_none()));
        match target {
            Some(t) if l.per_target > 0 => {
                casts.iter().filter(|c| c.target == Some(t.id)).count() < l.per_target as usize
            }
            _ => true,
        }
    }

    /// Records a cast of a monster at `cell` (the fighter there, if any) with the wait of its level.
    fn record_monster_cast(&mut self, caster: i64, spell: u32, cell: i32, cooldown: u32) {
        let target =
            self.fighters.iter().find(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none()).map(|f| f.id);
        self.record_launch(caster, spell, target, cooldown);
    }

    /// The range of a level for `caster` (spec 43, launch rules): the maximum gets the caster's range stat (117, with its
    /// buffs) when the level's `modifiable_range` is on; it is never below the minimum.
    fn spell_range(&self, caster: i64, level: &SpellLevel) -> (i32, i32) {
        let min = level.min_range;
        let mut max = i64::from(level.max_range);
        if level.modifiable_range {
            max += self.total_stats(caster).effect(crate::items::effect::RANGE);
            if max < i64::from(min) {
                max = i64::from(min) + 1;
            }
        }
        let max = i32::try_from(max).unwrap_or(i32::MAX);
        (min, max.max(min))
    }

    /// Whether a cast of a character is critical (spec 43): the spell's critical rate less the caster's critical bonus
    /// (effect 115), then the agility's divisor ([`formulas::critical_rate`]), then one draw of 1 to that rate.
    /// Monsters do not come here (their rate is the spell's, spec 43, volta 3).
    fn critical_hit(&self, caster: i64, outcome: &spells::Outcome, seed: u64) -> bool {
        if outcome.critical_rate == 0 {
            return false;
        }
        let stats = self.total_stats(caster);
        let rate = formulas::critical_rate(
            i64::from(outcome.critical_rate) - stats.effect(crate::items::effect::CRITICAL),
            stats.effect(crate::items::effect::AGILITY),
        );
        one_in(seed ^ CRITICAL_SALT, rate)
    }

    pub fn cast(
        &mut self,
        hero: i64,
        grid: &Grid,
        spell: u32,
        cell: i32,
        table: &SpellTable,
        known: &[Starting],
    ) -> Vec<ServerMessage> {
        if !self.is_my_turn(hero) {
            return refused();
        }
        let me = hero;
        let my_cell = self.cell_of(me);
        let my_ap = self.fighters.iter().find(|f| f.id == me).map_or(0, |f| f.ap);
        let (level, cost, spell_level) = if table.is_empty() {
            let fixed = Effect::new(spells::DAMAGE_EFFECTS[4], SPELL_DAMAGE, SPELL_DAMAGE);
            let fallback = SpellLevel {
                ap: SPELL_AP,
                min_range: 1,
                max_range: SPELL_RANGE,
                line_of_sight: false,
                effects: vec![fixed],
                area: String::new(),
                targets: Vec::new(),
                line_only: false,
                needs_empty: false,
                per_turn: 0,
                per_target: 0,
                cooldown: 0,
                modifiable_range: false,
                outcome: spells::Outcome::default(),
                needed_states: Vec::new(),
                forbidden_states: Vec::new(),
            };
            (SPELL_LEVEL, SPELL_AP, fallback)
        } else {
            let Some(start) = known.iter().find(|k| k.spell == spell) else { return refused() };
            let Some(l) = table.level(spell, start.level) else { return refused() };
            (start.level, l.ap, l.clone())
        };
        // the states the level needs or forbids (spec 47 §8): refused without a message, as the game does
        if !self.fighters.iter().find(|f| f.id == me).is_some_and(|f| states_allow(f, &spell_level)) {
            return refused();
        }
        // the checks of the game, in its order (spec 43, launch rules)
        if my_ap < cost {
            return refusal(me, Some(("1170", format!("{my_ap}~{cost}"))));
        }
        if grid.cell(cell).is_none() {
            return refusal(me, Some(("1172", String::new())));
        }
        if let Err(code) = direction_rules(grid, my_cell, cell, spell, &spell_level) {
            return refusal(me, Some((code, String::new())));
        }
        if spell_level.line_of_sight && !self.sight_clear(grid, me, cell) {
            return refusal(me, Some(("1174", String::new())));
        }
        let distance = grid.distance(my_cell, cell);
        let (min, max) = self.spell_range(me, &spell_level);
        if !(min..=max).contains(&distance) {
            return refusal(me, Some(("1171", format!("{min}~{max}~{distance}"))));
        }
        if self.on_cooldown(me, spell) {
            return refused();
        }
        let casts = self.launches(me, spell);
        if spell_level.per_turn > 0 && casts.len() >= spell_level.per_turn as usize {
            return refused();
        }
        let target =
            self.fighters.iter().find(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none()).map(|f| f.id);
        if let Some(t) = target {
            let on_target = casts.iter().filter(|l| l.target == Some(t)).count();
            if spell_level.per_target > 0 && on_target >= spell_level.per_target as usize {
                return refused();
            }
        }
        if let Some(f) = self.fighter_mut(me) {
            f.ap -= cost;
        }
        let n = self.next_action();
        let seed = (u64::from(spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
        // the failure (spec 43, critical and failure): nothing applies and nothing is recorded, the AP are still spent
        if one_in(seed ^ FAILURE_SALT, i64::from(spell_level.outcome.failure_rate)) {
            let mut out = vec![
                ServerMessage::ActionStarted(me),
                game(Some(n), FightAction::SpellFailed { caster: me, spell }),
                game(Some(n), FightAction::Ap { target: me, delta: -cost }),
                self.states(),
                ServerMessage::ActionFinishedBy { n: i64::from(n), id: me },
            ];
            if spell_level.outcome.failure_ends_turn {
                out.extend(self.pass(me, grid, table));
            }
            return out;
        }
        self.record_launch(me, spell, target, spell_level.cooldown);
        let critical = self.critical_hit(me, &spell_level.outcome, seed);
        // a critical applies the critical effects, with their targets and their part of the area
        let critical_level;
        let shown = if critical {
            critical_level = spell_level.critical_level();
            &critical_level
        } else {
            &spell_level
        };
        let mut effect_messages = self.cast_reveal(me, spell, n);
        effect_messages.extend(self.apply_spell(grid, me, cell, spell, shown, seed, n));
        let cast = |critical: bool| FightAction::SpellCast {
            caster: me,
            spell,
            cell: CellId(cell as u16),
            animation: spell_level.outcome.sprite,
            level,
            critical,
            infos: spell_level.outcome.sprite_infos.clone(),
        };
        let mut out = vec![ServerMessage::ActionStarted(me), game(Some(n), cast(false))];
        if critical {
            out.push(game(Some(n), cast(true)));
        }
        out.extend(effect_messages);
        out.push(game(Some(n), FightAction::Ap { target: me, delta: -cost }));
        out.push(self.states());
        out.push(ServerMessage::ActionFinishedBy { n: i64::from(n), id: me });
        out
    }

    /// The effects of a level cast by `caster` on `cell` (spec 43, as the game does). One draw of
    /// 0 to 99 decides the effects with a chance (`spells::chance_bands`). Each effect that applies hits the fighters
    /// [`Fight::effect_targets`] gives for its zone and its target number, one after the other, each with its own seed
    /// (the first one is the cast's seed). The summon (181) and the teleport act once, on the caster and the cell, as
    /// before: their cell rule is pending (spec 44).
    #[allow(clippy::too_many_arguments)]
    fn apply_spell(
        &mut self,
        grid: &Grid,
        caster: i64,
        cell: i32,
        spell: u32,
        level: &SpellLevel,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let jet = (roll(seed, 0) % 100) as i64;
        let applies = spells::chance_bands(&level.effects, jet);
        let mut out = Vec::new();
        for (num, (e, applies)) in level.effects.iter().zip(applies).enumerate() {
            // an area too short for this effect: the game fails to read the effect's zone and skips the effect
            if !applies || !level.has_zone(num) {
                continue;
            }
            // the summons and the clone (181, 180) act once from the caster, on the cell of the cast
            let self_buff = e.id == INVISIBILITY_EFFECT && SELF_INVISIBILITY_SPELLS.contains(&spell);
            // the carry takes the first fighter of the cell, the zone and the target number do not count (spec 43 R12)
            let mut targets =
                if e.id == 180 || e.id == 181 || e.id == spells::TELEPORT_EFFECT || self_buff || e.id == THROW_EFFECT {
                    vec![caster]
                } else if e.id == CARRY_EFFECT {
                    self.fighter_on_cell(cell).filter(|&t| t != caster).into_iter().collect()
                } else {
                    self.effect_targets(grid, caster, cell, level.zone(num), level.target(num))
                };
            // an instant damage effect of a hidden caster shows it, before any target is hit (spec 43 R11)
            if (91..=100).contains(&e.id) && e.turns <= 0 {
                out.extend(self.reveal(caster, spell, n));
            }
            // the swap trades with the first target only (spec 47 §17)
            if e.id == SWAP_EFFECT {
                targets.truncate(1);
            }
            for (k, target) in targets.into_iter().enumerate() {
                out.extend(self.apply_effect(grid, caster, target, cell, e, spell, seed.wrapping_add(k as u64), n));
            }
        }
        out
    }

    /// The living fighters an effect hits: those standing on the cells of its zone around
    /// `cell`, the zone cast from the caster's cell, that pass its target number `te`. Bit 5 (the caster) adds the caster's
    /// cell to the zone when it is not there. In fighter order; empty when `caster` is not a fighter.
    fn effect_targets(&self, grid: &Grid, caster: i64, cell: i32, zone: (ZoneShape, u32), te: u32) -> Vec<i64> {
        let Some(me) = self.fighters.iter().find(|f| f.id == caster) else { return Vec::new() };
        let mut cells = sight::zone(grid, cell, me.cell, zone.0, zone.1);
        if te & 32 != 0 && !cells.contains(&me.cell) {
            cells.push(me.cell);
        }
        self.fighters
            .iter()
            .filter(|f| f.life > 0 && f.carried_by.is_none() && cells.contains(&f.cell) && passes(te, me, f))
            .map(|f| f.id)
            .collect()
    }

    /// One effect of a spell cast by `caster` on `target`, with the messages it sends (in the game's order). The
    /// damage effects (96 to 100) take life; the life steal effects (91 to 95) take life and give the caster half of what
    /// was taken, up to its maximum life (the damage is cut at the life the target had, the heal comes after it); the heal
    /// (108) gives the target life up to its maximum. Other effects are not applied yet (spec 43), so they send nothing.
    // eight arguments with the receiver: the grid, the caster, its target, the spell's cell, the effect, the spell, the
    // seed of the draws and the number of the action; a struct would only rename them
    #[allow(clippy::too_many_arguments)]
    fn apply_effect(
        &mut self,
        grid: &Grid,
        caster: i64,
        target: i64,
        cell: i32,
        e: &Effect,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let roll = spells::draw(e.clone(), seed);
        match e.id {
            // a damage, life steal or heal with turns is put as a buff and acts at the start of each turn of the holder
            id if e.turns > 0 && OVER_TIME_EFFECTS.contains(&id) => self.put_over_time(caster, target, e, roll, spell),
            181 => self.summon_effect(caster, e, cell, seed),
            950 => self.put_state(caster, target, e, roll, spell, n),
            INVISIBILITY_EFFECT => self.put_invisibility(caster, target, e, spell, n),
            951 => self.take_state(caster, target, e, n),
            // carrying and throwing (spec 43 R12, spec 47 §24): the target is chosen in `apply_spell`
            CARRY_EFFECT => self.carry(caster, target, n),
            THROW_EFFECT => self.throw(grid, caster, cell, n),
            // the clone of a character (spec 43 R7-J2, R8-O3): `clone_hero` makes it, then its two messages go out
            180 => match self.clone_hero(caster, cell) {
                Some(id) => self.clone_messages(caster, id),
                None => Vec::new(),
            },
            606 | 607 | 608 | 609 | 611 => self.put_on_hit(caster, target, e, spell),
            79 | 788 => self.put_reacting(caster, target, e, spell),
            96..=100 => {
                let (raw, armour) = self.damage_before_hit(caster, target, e.id, roll);
                let (raw, mut out) = self.on_hit_buffs(caster, target, seed, n, spell, raw);
                out.extend(armour_message(caster, target, armour, n));
                let v = self.take_life(target, raw);
                out.push(game(Some(n), FightAction::Life { source: caster, target, delta: -v }));
                out.extend(self.free_dead_carriers(n));
                out
            }
            91..=95 => {
                let (raw, armour) = self.damage_before_hit(caster, target, e.id, roll);
                let (raw, mut out) = self.on_hit_buffs(caster, target, seed, n, spell, raw);
                let v = self.take_life(target, raw);
                let heal = self.heal_target(caster, v / 2);
                out.extend(armour_message(caster, target, armour, n));
                out.push(game(Some(n), FightAction::Life { source: caster, target, delta: -v }));
                out.extend(self.free_dead_carriers(n));
                out.push(game(Some(n), FightAction::Life { source: target, target: caster, delta: heal }));
                out
            }
            id if is_buff(id) => self.buff_effect(caster, target, e, roll, spell, n),
            spells::TELEPORT_EFFECT => self.teleport(grid, caster, cell, n),
            SWAP_EFFECT => self.swap(caster, target, spell),
            spells::PUSH_EFFECT => self.displace_target(grid, caster, target, e.min, false, n),
            spells::PULL_EFFECT => self.displace_target(grid, caster, target, e.min, true, n),
            spells::AP_REMOVAL => self.remove_points(caster, target, roll, seed, n, false, e.turns, spell),
            spells::MP_REMOVAL => self.remove_points(caster, target, roll, seed, n, true, e.turns, spell),
            spells::MP_GAIN => self.gain_mp(caster, target, roll, e.turns, spell, n),
            // a hidden target shows itself before the unbewitch (spec 43 R11)
            spells::UNBEWITCH => {
                let mut out = self.reveal(target, spell, n);
                out.extend(self.unbewitch(caster, target, n));
                out
            }
            spells::AP_STEAL => self.steal_points(caster, target, roll, seed, n, false, e.turns, spell),
            spells::MP_STEAL => self.steal_points(caster, target, roll, seed, n, true, e.turns, spell),
            spells::HEAL_EFFECT => {
                let stats = self.fighters.iter().find(|f| f.id == caster).map(|f| f.stats.clone()).unwrap_or_default();
                let healed = self.heal_target(target, formulas::heal(roll, &stats));
                vec![game(Some(n), FightAction::Heal { source: caster, target, amount: healed })]
            }
            _ => Vec::new(),
        }
    }

    /// What a cast shows of a hidden caster (spec 43 R11): a spell 0 (the melee blow) reveals it; any other spell shows
    /// the caster's cell to everyone (`Gf`) and the caster stays hidden. Empty for a caster that is not hidden.
    fn cast_reveal(&mut self, caster: i64, spell: u32, n: u32) -> Vec<ServerMessage> {
        if !self.fighters.iter().any(|f| f.id == caster && is_hidden(f)) {
            return Vec::new();
        }
        if spell == 0 {
            return self.reveal(caster, spell, n);
        }
        vec![ServerMessage::FighterPointed { fighter: caster, cell: self.cell_of(caster) as u16 }]
    }

    /// Takes the invisibility buff off `id` when `spell` reveals it (spec 43 R11): the fighter's own `GA;150` (actor and
    /// target itself, 0 turns) and its real cell to everyone (`GIC`). Empty when it is not hidden or the spell does not
    /// reveal (see [`NO_REVEAL_SPELLS`]).
    fn reveal(&mut self, id: i64, spell: u32, n: u32) -> Vec<ServerMessage> {
        if NO_REVEAL_SPELLS.contains(&spell) || !self.fighters.iter().any(|f| f.id == id && is_hidden(f)) {
            return Vec::new();
        }
        if let Some(f) = self.fighter_mut(id) {
            f.buffs.retain(|b| b.effect != INVISIBILITY_EFFECT);
        }
        vec![
            game(Some(n), FightAction::Invisibility { actor: id, target: id, turns: 0 }),
            ServerMessage::FightCells(vec![(id, CellId(self.cell_of(id) as u16))]),
        ]
    }

    /// Puts the invisibility buff (effect 150, spec 43 R11) on `target`, with the line's turns and value 0. A line with 0
    /// turns does nothing; the self-invisibility spells put it on the caster for three turns; a hidden fighter is
    /// skipped. The packet is `GA;150` with the turns minus one, to everyone.
    fn put_invisibility(&mut self, caster: i64, target: i64, e: &Effect, spell: u32, n: u32) -> Vec<ServerMessage> {
        if e.turns == 0 {
            return Vec::new();
        }
        let (holder, turns) = if SELF_INVISIBILITY_SPELLS.contains(&spell) {
            (caster, SELF_INVISIBILITY_TURNS)
        } else {
            (target, e.turns)
        };
        if self.fighters.iter().any(|f| f.id == holder && is_hidden(f)) {
            return Vec::new();
        }
        self.add_buff(holder, caster, INVISIBILITY_EFFECT, 0, turns, spell);
        vec![game(Some(n), FightAction::Invisibility { actor: caster, target: holder, turns: i64::from(turns) - 1 })]
    }

    /// Puts the state that the line names (its third value) on `target` (effect 950, spec 47 §4). The state is kept with
    /// the line's turns, and a state with 0 turns is not kept. A line with turns above 0 also puts a 950 buff, which takes
    /// the state off when it ends. The packet goes out in every case; the feiticos 139 skips the foes of the caster.
    fn put_state(&mut self, caster: i64, target: i64, e: &Effect, roll: i64, spell: u32, n: u32) -> Vec<ServerMessage> {
        let state = e.third;
        if state == -1 {
            return Vec::new();
        }
        let team = |id: i64| self.fighters.iter().find(|f| f.id == id).map(|f| f.team);
        if spell == 139 && team(caster) != team(target) {
            return Vec::new();
        }
        let turns = e.turns;
        if let Some(f) = self.fighter_mut(target) {
            if turns == 0 {
                f.states.remove(&state);
            } else {
                f.states.insert(state, turns);
            }
        }
        if turns > 0 {
            self.add_buff(target, caster, 950, roll, turns, spell);
            if let Some(b) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
                b.state = Some(state);
            }
        }
        vec![game(Some(n), FightAction::State { caster, target, state, on: true })]
    }

    /// Takes the state that the line names (its third value) off `target` (effect 951, spec 47 §6). A target without
    /// the state gets nothing. Else the state goes, and so do the 950 buffs of the target, all of them (the game does).
    fn take_state(&mut self, caster: i64, target: i64, e: &Effect, n: u32) -> Vec<ServerMessage> {
        let state = e.third;
        let has = self.fighters.iter().any(|f| f.id == target && f.states.contains_key(&state));
        if !has {
            return Vec::new();
        }
        if let Some(f) = self.fighter_mut(target) {
            f.states.remove(&state);
            f.buffs.retain(|b| b.effect != 950);
        }
        vec![game(Some(n), FightAction::State { caster, target, state, on: false })]
    }

    /// The first living fighter on `cell` that is not carried (spec 43 R12), None for a cell with nobody on it.
    fn fighter_on_cell(&self, cell: i32) -> Option<i64> {
        self.fighters.iter().find(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none()).map(|f| f.id)
    }

    /// The carried fighter of `carrier` follows it to `cell` (spec 47 §25, rule 1). It moves only when the carrier has the
    /// carrier state and the carried one the carried state, as the game checks both. Nothing is sent for it.
    fn drag_carried(&mut self, carrier: i64, cell: i32) {
        let Some(carried) = self.fighters.iter().find(|f| f.id == carrier).and_then(|f| f.carrying) else { return };
        if self.fighter_has_state(carrier, CARRIER_STATE) && self.fighter_has_state(carried, CARRIED_STATE) {
            if let Some(f) = self.fighter_mut(carried) {
                f.cell = cell;
            }
        }
    }

    /// The link of a carried fighter that walks is cut (spec 47 §25, rule 2), when its walk is accepted: both states go
    /// off, the carrier's packet first. Empty for a fighter that is not carried. No cell changes here.
    fn leave_carrier(&mut self, walker: i64) -> Vec<ServerMessage> {
        let Some(carrier) = self.fighters.iter().find(|f| f.id == walker).and_then(|f| f.carried_by) else {
            return Vec::new();
        };
        self.unlink(carrier, walker);
        vec![
            game(None, FightAction::State { caster: carrier, target: carrier, state: CARRIER_STATE, on: false }),
            game(None, FightAction::State { caster: walker, target: walker, state: CARRIED_STATE, on: false }),
        ]
    }

    /// The carried fighters of the carriers that died by damage are freed (spec 47 §25, rule 3): each loses the carried
    /// state and the link, and stays on the cell where its carrier fell. A carrier without the carrier state frees nobody
    /// (the game checks the state). A carried fighter that dies frees nothing (rule 4).
    fn free_dead_carriers(&mut self, n: u32) -> Vec<ServerMessage> {
        let dead: Vec<(i64, i64)> = self
            .fighters
            .iter()
            .filter(|f| f.life <= 0)
            .filter_map(|f| f.carrying.map(|carried| (f.id, carried)))
            .collect();
        let mut out = Vec::new();
        for (carrier, carried) in dead {
            if !self.fighter_has_state(carrier, CARRIER_STATE) {
                continue;
            }
            self.unlink(carrier, carried);
            out.push(game(
                Some(n),
                FightAction::State { caster: carried, target: carried, state: CARRIED_STATE, on: false },
            ));
            out.push(game(
                Some(n),
                FightAction::State { caster: carrier, target: carrier, state: CARRIER_STATE, on: false },
            ));
        }
        out
    }

    /// Carrying (effect 50, spec 43 R12): `target` goes to the cell of `caster`, `caster` gets the carrier state (3) and
    /// `target` the carried state (8), and the two are linked (spec 47 §24). Nothing is sent, and nothing moves, for a
    /// target with the rooted state (6) or a static summon, or for a target that is the caster itself.
    fn carry(&mut self, caster: i64, target: i64, n: u32) -> Vec<ServerMessage> {
        if target == caster {
            return Vec::new();
        }
        let Some(t) = self.fighters.iter().find(|f| f.id == target) else { return Vec::new() };
        if t.states.contains_key(&ROOTED_STATE) || t.template.is_some_and(|m| STATIC_SUMMONS.contains(&m)) {
            return Vec::new();
        }
        let Some(cell) = self.fighters.iter().find(|f| f.id == caster).map(|f| f.cell) else { return Vec::new() };
        if let Some(t) = self.fighter_mut(target) {
            t.cell = cell;
            t.carried_by = Some(caster);
            t.states.insert(CARRIED_STATE, 1);
        }
        if let Some(c) = self.fighter_mut(caster) {
            c.carrying = Some(target);
            c.states.insert(CARRIER_STATE, 1);
        }
        vec![
            game(Some(n), FightAction::State { caster, target: caster, state: CARRIER_STATE, on: true }),
            game(Some(n), FightAction::State { caster: target, target, state: CARRIED_STATE, on: true }),
            ServerMessage::GameAction {
                action: Some(n),
                kind: 50,
                fields: vec![caster.to_string(), target.to_string()],
            },
        ]
    }

    /// Throwing (effect 51, spec 43 R12): the fighter `caster` carries goes to `cell`, when `cell` is walkable in the
    /// fight and no living fighter that is not carried stands on it. Both states go off and the link is cut (spec 47
    /// §24). Nothing is sent when the cell is taken or when nobody is carried.
    fn throw(&mut self, grid: &Grid, caster: i64, cell: i32, n: u32) -> Vec<ServerMessage> {
        let free = grid.walkable(cell, true)
            && !self.fighters.iter().any(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none());
        if !free {
            return Vec::new();
        }
        self.set_down(caster, cell, n)
    }

    /// Puts the fighter `carrier` carries down on `cell` and cuts the link (spec 47 §24, §27): both states go off, the
    /// carrier's packet first, then the throw (`GA;51`) with the carrier as sender. Empty when nobody is carried.
    fn set_down(&mut self, carrier: i64, cell: i32, n: u32) -> Vec<ServerMessage> {
        let Some(carried) = self.fighters.iter().find(|f| f.id == carrier).and_then(|f| f.carrying) else {
            return Vec::new();
        };
        if let Some(f) = self.fighter_mut(carried) {
            f.cell = cell;
        }
        self.unlink(carrier, carried);
        vec![
            game(Some(n), FightAction::State { caster: carrier, target: carrier, state: CARRIER_STATE, on: false }),
            game(Some(n), FightAction::State { caster: carried, target: carried, state: CARRIED_STATE, on: false }),
            ServerMessage::GameAction {
                action: Some(n),
                kind: 51,
                fields: vec![carrier.to_string(), cell.to_string()],
            },
        ]
    }

    /// Cuts the link of `carrier` and `carried` and takes their two states off (spec 47 §24). Nothing is sent here; the
    /// caller writes the packets, in the order of its case, and no cell changes.
    fn unlink(&mut self, carrier: i64, carried: i64) {
        if let Some(f) = self.fighter_mut(carried) {
            f.states.remove(&CARRIED_STATE);
            f.carried_by = None;
        }
        if let Some(f) = self.fighter_mut(carrier) {
            f.states.remove(&CARRIER_STATE);
            f.carrying = None;
        }
    }

    /// Puts a damage, life steal or heal over time (`e.turns` > 0) on `target` as a buff of the effect, with the roll
    /// of the cast as its value. Only its `GIE` packet is sent now (sent without a `GA`): the effect is
    /// rolled again at the start of each turn of the holder ([`Fight::begin_turn_effects`]).
    fn put_over_time(&mut self, caster: i64, target: i64, e: &Effect, roll: i64, spell: u32) -> Vec<ServerMessage> {
        let b = self.add_buff(target, caster, e.id, roll, e.turns, spell);
        if let Some(last) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
            last.over_time = Some(e.clone());
        }
        // the game's `addBuff(..., sendGA = false, sendGIE = true)` on a damage with turns: the packet only
        vec![ServerMessage::FightBuff(gie_packet(&b, target, caster, spell, Some(e)))]
    }

    /// Puts a reacting buff of the effects 606 to 609 or 611 on `target`: it holds the first value of the line as the
    /// characteristic to add, and the line keeps its dice for [`Fight::on_hit_buffs`]. Only the `GIE` packet is sent
    /// (sent without a `GA`).
    fn put_on_hit(&mut self, caster: i64, target: i64, e: &Effect, spell: u32) -> Vec<ServerMessage> {
        let b = self.add_buff(target, caster, e.id, e.min, e.turns, spell);
        if let Some(last) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
            last.on_hit = Some(e.clone());
        }
        vec![ServerMessage::FightBuff(gie_packet(&b, target, caster, spell, Some(e)))]
    }

    /// Puts the reacting buff of the effect 79 or 788 on `target`, with the `GIE` packet only (the game's `addBuff`
    /// without a `GA`). The effect 79 needs turns and holds -1, with `caster` as its caster; the effect 788 holds its
    /// first value (the characteristic) and its own holder as caster. The line keeps its values for
    /// [`Fight::on_hit_buffs`].
    fn put_reacting(&mut self, caster: i64, target: i64, e: &Effect, spell: u32) -> Vec<ServerMessage> {
        let (buff_caster, value) = match e.id {
            79 if e.turns >= 1 => (caster, -1),
            788 => (target, e.min),
            _ => return Vec::new(),
        };
        let b = self.add_buff(target, buff_caster, e.id, value, e.turns, spell);
        if let Some(last) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
            last.on_hit = Some(e.clone());
        }
        vec![ServerMessage::FightBuff(gie_packet(&b, target, caster, spell, Some(e)))]
    }

    /// The reacting buffs of `target` when it takes damage from `caster` with the spell `spell`, in the game's order:
    /// first the effects 79 (the damage multiplied, or turned into a heal by a chance), then the effect 788 (a
    /// characteristic gained, see [`Fight::gain_punishment`]), then the effects 606 to 609 and 611. Takes the `raw`
    /// damage (before the life is taken) and returns it as changed, with the messages. The 606 roll is taken with the
    /// damage: its characteristic is added after the damage is worked out, as the game's hook does.
    fn on_hit_buffs(
        &mut self,
        caster: i64,
        target: i64,
        seed: u64,
        n: u32,
        spell: u32,
        raw: i64,
    ) -> (i64, Vec<ServerMessage>) {
        let reacting: Vec<Buff> = self
            .fighter_mut(target)
            .map(|f| f.buffs.iter().filter(|b| b.on_hit.is_some()).cloned().collect())
            .unwrap_or_default();
        let mut raw = raw;
        for (i, b) in reacting.iter().enumerate() {
            let Some(line) = b.on_hit.as_ref().filter(|l| l.id == 79) else { continue };
            // the game's draw from 0 to 99: under the chance, the damage turns into a heal, capped at the life missing
            let jet = (roll(seed, 0x0079_0000 + i as u64) % 100) as i64;
            raw = if jet < line.third {
                let heal = -(raw * line.max);
                heal.max(-self.missing_life(target))
            } else {
                raw * line.min
            };
        }
        let mut out = Vec::new();
        // the effect 788 does not trigger for these spells (the game's list)
        if !matches!(spell, 66 | 71 | 196 | 213 | 181 | 200) {
            for b in &reacting {
                let Some(line) = b.on_hit.as_ref().filter(|l| l.id == 788) else { continue };
                let factor = if self.is_character_side(caster) { 2 } else { 1 };
                out.extend(self.gain_punishment(caster, target, b.value as u32, raw / factor, line.max, n));
            }
        }
        for (i, b) in reacting.iter().enumerate() {
            let Some(line) = b.on_hit.as_ref().filter(|l| matches!(l.id, 606..=609 | 611)) else { continue };
            let jet = self.on_hit_jet(caster, target, line, roll(seed, 0x0606_0000 + i as u64));
            let stat = b.value as u32;
            let added = self.add_buff(target, caster, stat, jet, -1, b.spell);
            // the game's flag for the characteristic: listed effects and listed spells are debuffable, 293 never
            let debuffable = stat != 293 && (DEBUFF_SPELLS.contains(&b.spell) || matches!(stat, 125 | 114 | 606..=611));
            if let Some(last) = self.fighter_mut(target).and_then(|f| f.buffs.last_mut()) {
                last.debuffable = debuffable;
            }
            out.push(ServerMessage::FightBuff(gie_packet(&added, target, caster, b.spell, None)));
            out.push(game(Some(n), FightAction::Buff { effect: stat as i32, caster, target, value: jet, turns: -1 }));
        }
        (raw, out)
    }

    /// The effect 788 for one characteristic: the gain (the damage divided, `gain`) cut to the cap `max` less what the
    /// fighter already has of it in this fight. Nothing when the cut gain is 0 (the game's `gain == 0`); a negative
    /// gain, from a damage turned into a heal, is kept and subtracted (spec 42, R9-OURS). A gain of life (125) goes to
    /// the life, capped at the maximum life (the game's `setPdv`), with `GA;110` carrying the whole gain; any other gain
    /// is a buff of 5 turns with its `GA;7`.
    fn gain_punishment(
        &mut self,
        caster: i64,
        target: i64,
        stat: u32,
        gain: i64,
        max: i64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let old = self.punishment_of(target, stat);
        let gain = gain.min(max - old);
        if gain == 0 {
            return Vec::new();
        }
        if let Some(f) = self.fighter_mut(target) {
            match f.punishments.iter_mut().find(|(s, _)| *s == stat) {
                Some(slot) => slot.1 = old + gain,
                None => f.punishments.push((stat, old + gain)),
            }
        }
        if stat == 125 {
            if let Some(f) = self.fighter_mut(target) {
                f.life = (f.life + gain).min(f.max_life);
            }
            return vec![game(
                Some(n),
                FightAction::Points { kind: 110, actor: caster, target, delta: gain, turns: None },
            )];
        }
        // spell 0 stands for the game's -1 (no spell) on this buff
        let added = self.add_buff(target, caster, stat, gain, 5, 0);
        vec![
            ServerMessage::FightBuff(gie_packet(&added, target, caster, 0, None)),
            game(Some(n), FightAction::Buff { effect: stat as i32, caster, target, value: gain, turns: 5 }),
        ]
    }

    /// The life `id` is missing up to its maximum (0 when it has all or is not in the fight).
    fn missing_life(&self, id: i64) -> i64 {
        self.fighters.iter().find(|f| f.id == id).map_or(0, |f| (f.max_life - f.life).max(0))
    }

    /// The total the effect 788 has given `id` in this fight (0 for none).
    fn punishment_of(&self, id: i64, stat: u32) -> i64 {
        self.fighters
            .iter()
            .find(|f| f.id == id)
            .and_then(|f| f.punishments.iter().find(|(s, _)| *s == stat))
            .map_or(0, |(_, total)| *total)
    }

    /// Whether `id` counts as a character's side for the effect 788's divisor: a character, or a summon of one.
    fn is_character_side(&self, id: i64) -> bool {
        self.fighters.iter().find(|f| f.id == id).is_some_and(|f| f.team == 0 || f.summoner.is_some())
    }

    /// The roll of a reacting buff's dice: the maximum when `target` has the effect 782, the
    /// minimum when `caster` has 781, otherwise a draw from `seed`; no dice gives 0.
    fn on_hit_jet(&self, caster: i64, target: i64, line: &Effect, seed: u64) -> i64 {
        let has = |id: i64, effect: u32| {
            self.fighters.iter().find(|f| f.id == id).is_some_and(|f| f.buffs.iter().any(|b| b.effect == effect))
        };
        let (low, high) = jet_bounds(line.dice);
        if has(target, 782) {
            high
        } else if has(caster, 781) {
            low
        } else if line.dice.is_some() {
            spells::draw(line.clone(), seed)
        } else {
            0
        }
    }

    /// The over-time effects of fighter `id` at the start of its turn, in the order of [`OVER_TIME_EFFECTS`] and then of
    /// its buffs. Each is applied once more as an immediate effect from its caster (the same path as a cast, so the armour
    /// and the messages are the same). The loop stops when the holder dies, so a dead fighter does not play.
    fn begin_turn_effects(&mut self, grid: &Grid, id: i64, out: &mut Vec<ServerMessage>) {
        for effect in OVER_TIME_EFFECTS {
            let held: Vec<Buff> = self
                .fighters
                .iter()
                .find(|f| f.id == id)
                .map(|f| f.buffs.iter().filter(|b| b.effect == effect && b.over_time.is_some()).cloned().collect())
                .unwrap_or_default();
            for b in held {
                let Some(e) = b.over_time else { continue };
                if !self.alive(id) {
                    return;
                }
                let once = Effect { turns: 0, ..e };
                let n = self.next_action();
                let cell = self.cell_of(id);
                let seed = (u64::from(b.spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
                out.extend(self.apply_effect(grid, b.caster, id, cell, &once, b.spell, seed, n));
            }
        }
    }

    /// Teleport (4) of the caster to `cell`, when the cell is walkable in the fight and no living fighter holds it (the
    /// game does nothing else when it is not: the AP is still spent). Sends `GA;4`.
    fn teleport(&mut self, grid: &Grid, caster: i64, cell: i32, n: u32) -> Vec<ServerMessage> {
        // a carrier or a carried fighter does not teleport (spec 47 §25, rule 5)
        if self.fighters.iter().any(|f| f.id == caster && (f.carrying.is_some() || f.carried_by.is_some())) {
            return Vec::new();
        }
        let free = grid.walkable(cell, true) && !self.fighters.iter().any(|f| f.life > 0 && f.cell == cell);
        if !free {
            return Vec::new();
        }
        if let Some(f) = self.fighter_mut(caster) {
            f.cell = cell;
        }
        vec![game(Some(n), FightAction::Displace { kind: 4, actor: caster, target: caster, cell: CellId(cell as u16) })]
    }

    /// The cell a fighter reaches from `start` by sliding up to `steps` cells along `dir`: it stops before a cell that
    /// is not walkable in the fight or that a living fighter holds (as the game does, without traps).
    fn slide(&self, grid: &Grid, start: i32, dir: u8, steps: i64) -> i32 {
        let mut at = start;
        for _ in 0..steps.max(0) {
            let next = grid.neighbor(at, dir, true);
            if next < 0 || !grid.walkable(next, true) || self.fighters.iter().any(|f| f.life > 0 && f.cell == next) {
                break;
            }
            at = next;
        }
        at
    }

    /// Push (5) or pull (6) of `target`, `steps` cells: away from the caster, or towards it when `pull`. The target moves
    /// to the cell it reaches (no message when it cannot move). The message is `GA;5` from the target (push) or from the
    /// caster (pull), as the game sends it. The origin is the caster's cell (the target stands on the spell's cell).
    fn displace_target(
        &mut self,
        grid: &Grid,
        caster: i64,
        target: i64,
        steps: i64,
        pull: bool,
        n: u32,
    ) -> Vec<ServerMessage> {
        // a rooted target does not move, by push or by pull (spec 47 §10): no cell is worked out, no packet goes out
        if self.fighters.iter().any(|f| f.id == target && f.states.contains_key(&ROOTED_STATE)) {
            return Vec::new();
        }
        let origin = self.cell_of(caster);
        let from = self.cell_of(target);
        // the game's direction rule (spec 44 §66): no straight line from the origin, no direction, no move
        let Some(mut dir) = sight::straight_direction(grid, origin, from) else { return Vec::new() };
        if pull {
            dir = grid::opposite(dir);
        }
        let to = self.slide(grid, from, dir, steps);
        if to == from {
            return Vec::new();
        }
        if let Some(f) = self.fighter_mut(target) {
            f.cell = to;
        }
        let actor = if pull { caster } else { target };
        let mut out = vec![game(Some(n), FightAction::Displace { kind: 5, actor, target, cell: CellId(to as u16) })];
        // a carrier that moves sets the one it carries down on the cell it left (spec 47 §27)
        out.extend(self.set_down(target, from, n));
        out
    }

    /// Points of AP (or MP when `mp`) that `target` keeps against `value` points of a spell of `caster`: the game's
    /// (`formulas::points_lost`), with our draws (a number from 0 to 100 for each point, from `seed`). The game
    /// does not cap the loss at the points the target has left this turn.
    fn points_taken(&self, caster: i64, target: i64, value: i64, mp: bool, seed: u64) -> i64 {
        let (Some(c), Some(t)) =
            (self.fighters.iter().find(|f| f.id == caster), self.fighters.iter().find(|f| f.id == target))
        else {
            return 0;
        };
        // the chance reads the target's total points (base plus buffs), not the ones it has left this turn
        let (dodge, max, total) = if mp {
            (formulas::id::DODGE_MP, t.max_mp, t.max_mp + self.buff_points(target, true))
        } else {
            (formulas::id::DODGE_AP, t.max_ap, t.max_ap + self.buff_points(target, false))
        };
        // the game reads both dodges with its stat rules (wisdom and losses count): the caster's from its sheet
        // without the fight buffs, the target's with them
        let caster_dodge = c.stats.effect(dodge);
        let target_dodge = self.total_stats(target).effect(dodge);
        let mut index = 0;
        formulas::points_lost(value, total, max, caster_dodge, target_dodge, || {
            index += 1;
            (roll(seed, index) % 101) as i64
        })
    }

    /// Sets the AP (or MP) of the fighter `id` down by `amount` (never below 0).
    fn take_points(&mut self, id: i64, mp: bool, amount: i64) {
        if let Some(f) = self.fighter_mut(id) {
            if mp {
                f.mp = (f.mp - amount).max(0);
            } else {
                f.ap = (f.ap - amount).max(0);
            }
        }
    }

    /// Gives `amount` AP (or MP when `mp`) to the fighter `id`.
    fn give_points(&mut self, id: i64, mp: bool, amount: i64) {
        if let Some(f) = self.fighter_mut(id) {
            if mp {
                f.mp += amount;
            } else {
                f.ap += amount;
            }
        }
    }

    /// AP removal (101) and MP removal (127) of a spell (`_127`): the target loses the
    /// points the draw gives that its dodge does not keep, as a buff of `turns` turns (`Fight::add_buff`, no message when
    /// put). The dodged points are `GA;308` (AP) or `GA;309` (MP) from the caster. The loss is announced with `GA;101` or
    /// `GA;127` as the target's own action: always for AP, and for MP only when the buff lasts one turn or less (the
    /// game's condition). The game takes the points off at once only for the AP of the fighter whose turn it is
    /// The MP of 127 is not taken off at once, and the loss is read from the buff at the start of the
    /// next turn (`Fight::buff_points`).
    // Eight inputs, as `apply_effect` takes them: the buff needs the caster, the target, the draw, its seed, its spell,
    // its turns and the message number; a struct would only move them.
    #[allow(clippy::too_many_arguments)]
    fn remove_points(
        &mut self,
        caster: i64,
        target: i64,
        value: i64,
        seed: u64,
        n: u32,
        mp: bool,
        turns: i32,
        spell: u32,
    ) -> Vec<ServerMessage> {
        let lost = self.points_taken(caster, target, value, mp, seed);
        let mut out = Vec::new();
        if value > lost {
            let dodged_kind = if mp { 309 } else { 308 };
            out.push(game(
                Some(n),
                FightAction::Dodged { kind: dodged_kind, actor: caster, target, points: value - lost },
            ));
        }
        if lost > 0 {
            let kind = if mp { 127 } else { 101 };
            self.add_buff(target, caster, kind, lost, turns, spell);
            if !mp || turns <= 1 {
                out.push(game(
                    Some(n),
                    FightAction::Points { kind: kind as i32, actor: target, target, delta: -lost, turns: None },
                ));
            }
            if !mp && self.is_active(target) {
                self.take_points(target, false, lost);
            }
        }
        out
    }

    /// MP gain (128) of a spell (but not the repeated 115): the target gets the points as a
    /// buff of `turns` turns, announced as `GA;128` from the caster. The caster's own MP also goes up at once when it is
    /// its turn (ours: the same rule for the caster only).
    fn gain_mp(&mut self, caster: i64, target: i64, value: i64, turns: i32, spell: u32, n: u32) -> Vec<ServerMessage> {
        let b = self.add_buff(target, caster, 128, value, turns, spell);
        if target == caster && self.is_active(caster) {
            self.give_points(caster, true, value);
        }
        vec![game(
            Some(n),
            FightAction::Points { kind: 128, actor: caster, target, delta: value, turns: Some(i64::from(b.turns)) },
        )]
    }

    /// True when `id` is the fighter whose turn it is.
    fn is_active(&self, id: i64) -> bool {
        self.order.get(self.current) == Some(&id)
    }

    /// Unbewitch (132) of the target: takes off the buffs that can be
    /// taken off, except those of the spells 431, 433, 437, 441, 443, 1104 and 1105 (kept); the buffs of the spells 52, 197
    /// and 228 go without a message. When the caster is the target, each taken-off gain or loss of AP or MP is announced
    /// and undone (78 and 128: `GA;127` and the MP goes down; 111 and 120: `GA;101` and the AP goes down; 168: `GA;111` and
    /// the AP goes up; 169: `GA;128` and the MP goes up). Then `GA;132`. Ours: the hidden state is not read.
    fn unbewitch(&mut self, caster: i64, target: i64, n: u32) -> Vec<ServerMessage> {
        let Some(f) = self.fighters.iter().find(|f| f.id == target) else { return Vec::new() };
        let buffs = f.buffs.clone();
        let mut out = Vec::new();
        let mut kept = Vec::new();
        let mut undo = Vec::new();
        for b in buffs {
            let gone = if b.effect == 293 {
                false
            } else {
                match b.spell {
                    52 | 197 | 228 => true,
                    431 | 433 | 437 | 441 | 443 | 1104 | 1105 => false,
                    _ => b.debuffable,
                }
            };
            if !gone {
                kept.push(b);
            } else if caster == target && !matches!(b.spell, 52 | 197 | 228) {
                undo.push(b);
            }
        }
        if let Some(f) = self.fighter_mut(target) {
            f.buffs = kept;
        }
        for b in undo {
            let v = b.value;
            let message = match b.effect {
                78 | 128 => {
                    self.take_points(target, true, v);
                    Some((127, -v))
                }
                111 | 120 => {
                    self.take_points(target, false, v);
                    Some((101, -v))
                }
                168 => {
                    self.give_points(target, false, v);
                    Some((111, v))
                }
                169 => {
                    self.give_points(target, true, v);
                    Some((128, v))
                }
                _ => None,
            };
            if let Some((kind, delta)) = message {
                out.push(game(Some(n), FightAction::Points { kind, actor: target, target, delta, turns: None }));
            }
        }
        out.push(game(Some(n), FightAction::Unbewitch { caster, target }));
        out
    }

    /// AP steal (84) and MP steal (77) of a spell (`_77`, one target at a time). The
    /// target gets a buff of the points it loses (101 or 127) for `turns` turns (1 when the spell gives 0), announced
    /// with `GIE` and then `GA;101` or `GA;127` with the spell's own turns; the points leave it at its next turn. The
    /// caster gets the points as a buff (111 or 128: 0 turns for an AP steal, the spell's turns for an MP steal),
    /// announced as `GA` with the turns it stores and then `GIE`, and its own AP or MP goes up at once when it is the
    /// fighter whose turn it is. The dodged points are `GA;308` (AP) or `GA;309` (MP). Specification:
    /// `ESPECIFICACOES/42-formulas.md`, R7-G2.
    #[allow(clippy::too_many_arguments)]
    fn steal_points(
        &mut self,
        caster: i64,
        target: i64,
        value: i64,
        seed: u64,
        n: u32,
        mp: bool,
        turns: i32,
        spell: u32,
    ) -> Vec<ServerMessage> {
        let lost = self.points_taken(caster, target, value, mp, seed);
        let mut out = Vec::new();
        let dodged_kind = if mp { 309 } else { 308 };
        if value > lost {
            out.push(game(
                Some(n),
                FightAction::Dodged { kind: dodged_kind, actor: caster, target, points: value - lost },
            ));
        }
        if lost > 0 {
            let (loss_kind, gain_kind) = if mp { (127, 128) } else { (101, 111) };
            let loss_turns = if turns == 0 { 1 } else { turns };
            let loss = self.add_buff(target, caster, loss_kind, lost, loss_turns, spell);
            out.push(ServerMessage::FightBuff(gie_packet(&loss, target, caster, spell, None)));
            out.push(game(
                Some(n),
                FightAction::Points {
                    kind: loss_kind as i32,
                    actor: caster,
                    target,
                    delta: -lost,
                    turns: Some(i64::from(turns)),
                },
            ));
            let gain_turns = if mp { turns } else { 0 };
            let gain = self.add_buff(caster, caster, gain_kind, lost, gain_turns, spell);
            out.push(game(
                Some(n),
                FightAction::Buff {
                    effect: gain_kind as i32,
                    caster,
                    target: caster,
                    value: gain.value,
                    turns: i64::from(gain.turns),
                },
            ));
            out.push(ServerMessage::FightBuff(gie_packet(&gain, caster, caster, spell, None)));
            if self.is_active(caster) {
                self.give_points(caster, mp, lost);
            }
        }
        out
    }

    /// Gives `amount` life to the fighter `id`, up to its maximum life, and returns what it got (0 when less than 1 is
    /// due: the game sends no heal below 1). Used by the heal spell (108).
    fn heal_target(&mut self, id: i64, amount: i64) -> i64 {
        let Some(f) = self.fighter_mut(id) else { return 0 };
        let missing = (f.max_life - f.life).max(0);
        let healed = amount.min(missing);
        if healed < 1 {
            return 0;
        }
        f.life += healed;
        healed
    }

    /// Plays the turns after the one that just ended: the next living fighter gets its AP and MP back and its turn starts;
    /// a monster plays its turn at once (`monster_turn`) and its turn ends. Stops at the character's turn or at the end.
    fn next_turn(&mut self, grid: &Grid, table: &SpellTable, out: &mut Vec<ServerMessage>) {
        self.turn_since = None;
        loop {
            if self.outcome().is_some() {
                return;
            }
            let n = self.order.len();
            let next = (1..=n).map(|k| (self.current + k) % n).find(|&i| self.alive(self.order[i]));
            let Some(i) = next else { return };
            self.current = i;
            let id = self.order[i];
            let (ap, mp) = (self.buff_points(id, false), self.buff_points(id, true));
            if let Some(f) = self.fighter_mut(id) {
                f.ap = (f.max_ap + ap).max(0);
                f.mp = (f.max_mp + mp).max(0);
            }
            self.begin_turn_effects(grid, id, out);
            if self.outcome().is_some() {
                return;
            }
            // a fighter killed by an over-time effect does not play its turn
            if !self.alive(id) {
                continue;
            }
            out.push(self.states());
            out.push(ServerMessage::TurnStarted { id, time_ms: TURN_MS });
            if self.heroes.contains(&id) {
                return;
            }
            self.monster_turn(grid, table, id, out);
            if self.outcome().is_some() {
                return;
            }
            out.extend(self.end_turn_buffs(id));
            out.push(ServerMessage::TurnFinished(id));
        }
    }

    /// The damage of a direct hit of effect `effect` from `caster` on `target` before the target's life is taken: the
    /// roll `roll` through `formulas::damage_with_armour` (the caster's characteristics and damage, the target's
    /// resistances; characters are team 0). Both fighters count with their buffs ([`Fight::total_stats`]).
    ///
    /// Returns that damage and the damage the target's armours took off (`GA;105` when above 0).
    fn damage_before_hit(&self, caster: i64, target: i64, effect: u32, roll: i64) -> (i64, i64) {
        let element =
            Element::of_damage_effect(effect).or_else(|| Element::of_steal_effect(effect)).unwrap_or(Element::Neutral);
        let Some(from) = self.fighters.iter().find(|f| f.id == caster) else { return (0, 0) };
        let Some(to) = self.fighters.iter().find(|f| f.id == target) else { return (0, 0) };
        let (from_team, to_character) =
            (if from.summoner.is_some() { 1 } else { from.team }, to.team == 0 && to.summoner.is_none());
        let (from_stats, to_stats) = (self.total_stats(caster), self.total_stats(target));
        let armour = self.armour_of(target, element, &to_stats);
        let v = formulas::damage_with_armour(
            roll,
            element,
            &from_stats,
            from_team == 0,
            &Target { stats: &to_stats, is_character: to_character },
            armour,
        );
        (v, armour)
    }

    /// Takes `raw` damage from `target`'s life as the game does: a character loses a tenth of the damage from its
    /// maximum life (`formulas::erosion`), then the damage is cut to the life left. A negative `raw` is a heal (the
    /// effect 79), capped at the maximum life. Returns the life taken, negative when the target was healed.
    fn take_life(&mut self, target: i64, raw: i64) -> i64 {
        let Some(to_character) =
            self.fighters.iter().find(|f| f.id == target).map(|f| f.team == 0 && f.summoner.is_none())
        else {
            return 0;
        };
        let Some(f) = self.fighter_mut(target) else { return 0 };
        if to_character {
            f.max_life -= formulas::erosion(raw);
        }
        let before = f.life;
        let v = raw.min(before.max(0));
        f.life = (before - v).min(f.max_life);
        let taken = before - f.life;
        if f.life <= 0 {
            self.kill_summons(target);
        }
        taken
    }

    /// The numbers of fighter `id` with its buffs added (the game's: base plus).
    pub fn total_stats(&self, id: i64) -> FightStats {
        let Some(f) = self.fighters.iter().find(|f| f.id == id) else { return FightStats::default() };
        let mut stats = f.stats.clone();
        for b in &f.buffs {
            stats.add(b.effect, b.value);
        }
        stats
    }

    /// The AP (or MP) the buffs of fighter `id` add to its sheet at the start of its turn (`FightStats::effect` of the
    /// buffs alone: AP gains 111 and 120 minus losses 101 and 168; MP gains 128 and 78 minus losses 127 and 169). The
    /// sheet's own points (the worn objects too) are `max_ap` and `max_mp`, so the turn starts with their sum.
    pub fn buff_points(&self, id: i64, mp: bool) -> i64 {
        let Some(f) = self.fighters.iter().find(|f| f.id == id) else { return 0 };
        let mut stats = FightStats::default();
        for b in &f.buffs {
            stats.add(b.effect, b.value);
        }
        if mp {
            stats.effect(formulas::id::MP)
        } else {
            stats.effect(formulas::id::AP)
        }
    }

    /// Damage the armours of `target` take off a hit of `element`: each 265 buff that counts
    /// for the element (`formulas::armour_owner`), with the characteristics of its caster or of the wearer, and each 105
    /// buff with the wearer's.
    fn armour_of(&self, target: i64, element: Element, wearer: &FightStats) -> i64 {
        let Some(f) = self.fighters.iter().find(|f| f.id == target) else { return 0 };
        let mut total = 0;
        for b in &f.buffs {
            let owner = match b.effect {
                ARMOUR_BUFF => formulas::armour_owner(b.spell, element),
                REDUCTION_BUFF => Some(formulas::ArmourOwner::Wearer),
                _ => None,
            };
            total += match owner {
                Some(formulas::ArmourOwner::Caster) => formulas::armour(b.value, element, &self.total_stats(b.caster)),
                Some(formulas::ArmourOwner::Wearer) => formulas::armour(b.value, element, wearer),
                None => 0,
            };
        }
        total
    }

    /// A buff effect of a spell (spec 43, group 4): the value is the effect's roll; a characteristic steal (266 to 271)
    /// puts the loss on the target and the characteristic on the caster. Each buff is announced with
    /// `GA;<effect>;<caster>;<holder>,<value>,<turns>`, but the 105 reduction, which the game puts silently.
    fn buff_effect(
        &mut self,
        caster: i64,
        target: i64,
        e: &Effect,
        roll: i64,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        let plain = !CHARACTERISTIC_STEALS.iter().any(|(steal, _, _)| *steal == e.id);
        let mut put = |fight: &mut Fight, holder: i64, effect: u32| {
            let b = fight.add_buff(holder, caster, effect, roll, e.turns, spell);
            if effect != REDUCTION_BUFF {
                out.push(game(
                    Some(n),
                    FightAction::Buff {
                        effect: effect as i32,
                        caster,
                        target: holder,
                        value: b.value,
                        turns: i64::from(b.turns),
                    },
                ));
                if plain {
                    out.extend(gie_side_packet(&b, holder, spell, e).map(ServerMessage::FightBuff));
                    out.push(ServerMessage::FightBuff(gie_packet(&b, holder, caster, spell, Some(e))));
                }
            }
        };
        if let Some(&(_, loss, gain)) = CHARACTERISTIC_STEALS.iter().find(|(steal, _, _)| *steal == e.id) {
            put(self, target, loss);
            put(self, caster, gain);
        } else {
            put(self, target, e.id);
        }
        out
    }

    /// Puts a buff on `holder` and returns it, with the game's count of turns: a shield spell
    /// cast on someone else gets one more turn; a buff the caster puts on itself gets one more turn too (it is counted
    /// down at the end of the turn in which it was cast), but for the effects 84 and 950, the spell 446, and the spells
    /// 114, 138 and 170; a monster's buff of 0 turns lasts the whole fight (-1).
    pub fn add_buff(&mut self, holder: i64, caster: i64, effect: u32, value: i64, turns: i32, spell: u32) -> Buff {
        let mut d = turns;
        if SHIELD_SPELLS.contains(&spell) && holder != caster {
            d += 1;
        }
        if holder == caster && effect != 84 && effect != 950 && spell != 446 {
            d += 1;
            if matches!(spell, 114 | 138 | 170) {
                d -= 1;
            }
        }
        let monster = self.fighters.iter().any(|f| f.id == holder && f.team == 1);
        if monster && d == 0 {
            d = -1;
        }
        //: a listed spell or the effects 606 to 609, 611, 125 and 114 make it debuffable; the effect 293
        // never is (it wins last); the other effects take the caller's flag, which is false for the losses 101 and 127.
        let debuffable = effect != 293
            && (DEBUFF_SPELLS.contains(&spell)
                || matches!(effect, 606 | 607 | 608 | 609 | 611 | 125 | 114)
                || !matches!(effect, 101 | 127));
        let b = Buff { effect, value, turns: d, caster, spell, debuffable, over_time: None, on_hit: None, state: None };
        if let Some(f) = self.fighter_mut(holder) {
            f.buffs.push(b.clone());
            if effect == VITALITY_BUFF {
                f.life += value;
                f.max_life += value;
            }
        }
        b
    }

    /// Records a cast of `spell` by `caster` on `target` (a fighter, or none for an empty cell) that waits `cooldown`
    /// turns before the spell can be cast again.
    pub fn record_launch(&mut self, caster: i64, spell: u32, target: Option<i64>, cooldown: u32) {
        if let Some(f) = self.fighter_mut(caster) {
            f.launched.push(Launch { spell, target, cooldown: i32::try_from(cooldown).unwrap_or(i32::MAX) });
        }
    }

    /// The casts of `spell` by `caster` that count for its limits now.
    pub fn launches(&self, caster: i64, spell: u32) -> Vec<Launch> {
        self.fighters
            .iter()
            .find(|f| f.id == caster)
            .map_or_else(Vec::new, |f| f.launched.iter().filter(|l| l.spell == spell).copied().collect())
    }

    /// Whether `caster` has a cast of `spell` whose wait is not over yet.
    pub fn on_cooldown(&self, caster: i64, spell: u32) -> bool {
        self.launches(caster, spell).iter().any(|l| l.cooldown > 0)
    }

    /// The turn of `id` ends: its casts lose one turn of wait and those that reach zero or less are forgotten
    ///.
    fn count_down_launches(&mut self, id: i64) {
        if let Some(f) = self.fighter_mut(id) {
            f.launched.retain_mut(|l| {
                l.cooldown -= 1;
                l.cooldown > 0
            });
        }
    }

    /// The end of the turn of fighter `id` for the buffs: the shield buffs it cast, on
    /// any fighter, lose a turn; then its own buffs that are not shields lose a turn; a buff that reaches 0 turns, or
    /// whose caster is dead, goes. A buff of -1 turns never reaches 0.
    ///
    /// Returns the packets of the states that the 950 buffs which went took off (spec 47 §5).
    pub fn end_turn_buffs(&mut self, id: i64) -> Vec<ServerMessage> {
        self.count_down_launches(id);
        let hidden_by = self.fighter_buff_caster(id, INVISIBILITY_EFFECT);
        let mut lapsed = Vec::new();
        for f in &mut self.fighters {
            lapsed.extend(drop_buffs(f, |b| {
                if SHIELD_SPELLS.contains(&b.spell) && b.caster == id {
                    b.turns -= 1;
                    return b.turns != 0;
                }
                true
            }));
        }
        let dead: Vec<i64> = self.fighters.iter().filter(|f| f.life <= 0).map(|f| f.id).collect();
        if let Some(f) = self.fighter_mut(id) {
            lapsed.extend(drop_buffs(f, |b| {
                if SHIELD_SPELLS.contains(&b.spell) {
                    return true;
                }
                b.turns -= 1;
                b.turns != 0 && !dead.contains(&b.caster)
            }));
        }
        // the game names the caster in both fields of this packet, not the fighter who lost the state (spec 47 §5)
        let mut out: Vec<ServerMessage> = lapsed
            .into_iter()
            .map(|(state, caster)| game(None, FightAction::State { caster, target: caster, state, on: false }))
            .collect();
        // an invisibility that ends shows the fighter with the caster of the buff as actor (spec 43 R11)
        if let Some(by) = hidden_by {
            if !self.fighters.iter().any(|f| f.id == id && is_hidden(f)) {
                out.push(game(None, FightAction::Invisibility { actor: by, target: id, turns: 0 }));
                out.push(ServerMessage::FightCells(vec![(id, CellId(self.cell_of(id) as u16))]));
            }
        }
        out
    }

    /// The caster of the buff `effect` the fighter `id` carries, if it carries one.
    fn fighter_buff_caster(&self, id: i64, effect: u32) -> Option<i64> {
        self.fighters
            .iter()
            .find(|f| f.id == id)
            .and_then(|f| f.buffs.iter().find(|b| b.effect == effect).map(|b| b.caster))
    }

    /// The fighters' indexes in the order the game walks its fight list (spec 44 R10, 5b): the monsters' team (team 1)
    /// first, then the characters' (team 0), each team in the order of the hash map of its ids.
    fn game_walk(&self) -> Vec<usize> {
        let mut walk = Vec::with_capacity(self.fighters.len());
        for team in [1u8, 0u8] {
            let idx: Vec<usize> = (0..self.fighters.len()).filter(|&i| self.fighters[i].team == team).collect();
            let ids: Vec<i64> = idx.iter().map(|&i| self.fighters[i].id).collect();
            walk.extend(hash_bucket_order(&ids).into_iter().map(|k| idx[k]));
        }
        walk.extend((0..self.fighters.len()).filter(|&i| self.fighters[i].team > 1));
        walk
    }

    /// The living enemy nearest to monster `id`, summons included, as IA 1 asks for it: the game walks its fight list
    /// (see `game_walk`) and keeps one only when it is strictly nearer, so on a tie the first one walked wins. A hidden
    /// fighter is no candidate (spec 44 R10, 3). IA 1 walks towards it and attacks it (spec 44 §2, phase 3).
    fn nearest_foe(&self, grid: &Grid, id: i64) -> Option<i64> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (team, cell) = (me.team, me.cell);
        let mut best: Option<(i32, i64)> = None;
        for f in self
            .game_walk()
            .into_iter()
            .map(|i| &self.fighters[i])
            .filter(|f| f.team != team && f.life > 0 && !is_hidden(f))
        {
            let d = grid.distance(cell, f.cell);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, f.id));
            }
        }
        best.map(|(_, foe)| foe)
    }

    /// The living foes of fighter `id`, not hidden (spec 44 §21, §56 and R10, 3). The game picks them by life,
    /// lowest first, the first of the walk wins a tie, and returns them in a hash map keyed by id: its callers walk that
    /// map, so they see the bucket order of the game's map, which [`hash_bucket_order`] reproduces.
    fn foes_low_life_first(&self, id: i64) -> Vec<i64> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let team = me.team;
        let foes: Vec<&Fighter> = self
            .game_walk()
            .into_iter()
            .map(|i| &self.fighters[i])
            .filter(|f| f.team != team && f.life > 0 && !is_hidden(f))
            .collect();
        let ids: Vec<i64> = foes.iter().map(|f| f.id).collect();
        // the walk over the `ennemy` map, in its own order
        let mut left: Vec<usize> = hash_bucket_order(&ids);
        let mut picked: Vec<i64> = Vec::with_capacity(foes.len());
        while !left.is_empty() {
            let mut best = 0;
            for (k, &i) in left.iter().enumerate() {
                if foes[i].life < foes[left[best]].life {
                    best = k;
                }
            }
            picked.push(foes[left.remove(best)].id);
        }
        hash_bucket_order(&picked).into_iter().map(|k| picked[k]).collect()
    }

    /// The cell next to `start` nearest to `end` (spec 44 §43). It tries the eight directions
    /// a to h in that order and keeps a strictly nearer cell that is walkable in fight, has no living fighter and is not
    /// in `forbidden`; ties keep the first direction. Returns -1 when no neighbour beats `start`.
    /// Ours: a dead fighter does not block the cell (the game removes it from the cell).
    fn nearest_cell_around_ga(&self, grid: &Grid, start: i32, end: i32, forbidden: &[i32]) -> i32 {
        let mut best = 1000;
        let mut cell_id = start;
        for d in 0..8u8 {
            let c = grid.neighbor(start, d, true);
            if c < 0 {
                continue;
            }
            let dis = grid.distance(end, c);
            let occupied = self.fighters.iter().any(|f| f.cell == c && f.life > 0 && f.carried_by.is_none());
            if dis < best && grid.walkable(c, true) && !occupied && !forbidden.contains(&c) {
                best = dis;
                cell_id = c;
            }
        }
        if cell_id == start {
            -1
        } else {
            cell_id
        }
    }

    /// The living ally nearest to fighter `id` that is not a summon, the fighter itself excluded (
    /// spec 44 §13). The game walks its fight list (see `game_walk`) and keeps the first of the nearest, and it does
    /// not look at the hidden fighters here (spec 44 R10, 3 and 5b).
    #[allow(dead_code)] // the first caller is the Lapino IA (spec 44 §13); the tests use it now
    fn nearest_friend_no_summon(&self, grid: &Grid, id: i64) -> Option<i64> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (team, cell) = (me.team, me.cell);
        let mut best: Option<(i32, i64)> = None;
        for f in self
            .game_walk()
            .into_iter()
            .map(|i| &self.fighters[i])
            .filter(|f| f.id != id && f.team == team && f.life > 0 && f.summoner.is_none())
        {
            let d = grid.distance(cell, f.cell);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, f.id));
            }
        }
        best.map(|(_, friend)| friend)
    }

    /// The living ally nearest to fighter `id` as counts it (spec 44 §41): a summon counts only when
    /// the fighter itself is a summon, and a hidden one does not count (spec 44 R10, 3). The fight's list is walked in
    /// the game's order (`game_walk`), and the first of the nearest wins, as the game's strict `<` does.
    fn nearest_friend(&self, grid: &Grid, id: i64) -> Option<i64> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (team, cell, requester_is_summon) = (me.team, me.cell, me.summoner.is_some());
        let mut best: Option<(i32, i64)> = None;
        for f in self
            .game_walk()
            .into_iter()
            .map(|i| &self.fighters[i])
            .filter(|f| f.id != id && f.team == team && f.life > 0 && (f.summoner.is_none() || requester_is_summon))
            .filter(|f| !is_hidden(f))
        {
            let d = grid.distance(cell, f.cell);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, f.id));
            }
        }
        best.map(|(_, friend)| friend)
    }

    /// The living enemies of team `team` on the four diagonal neighbours of `cell` (`b`, `d`, `f`, `h`), in that order
    /// (spec 44 §75). With `return_null`, None when there is none or when all four
    /// are foes, as the game's flag does. Ours: one fighter per cell, and no hidden fighters.
    fn enemy_fighter_around(&self, grid: &Grid, cell: i32, team: u8, return_null: bool) -> Option<Vec<i64>> {
        let foes: Vec<i64> = [1u8, 3, 5, 7]
            .into_iter()
            .filter_map(|d| {
                let c = grid.neighbor(cell, d, false);
                self.fighters
                    .iter()
                    .find(|f| f.life > 0 && f.cell == c && f.team != team && f.carried_by.is_none())
                    .map(|f| f.id)
            })
            .collect();
        if return_null && (foes.is_empty() || foes.len() == 4) {
            return None;
        }
        Some(foes)
    }

    /// (spec 44 §76): the monster `id` walks round its target `target`, towards the free cell next
    /// to it that is nearest to the monster. Nothing when it stands next to the target, has no MP, or has no way there.
    /// When no such cell exists, it tries its foes by lowest life and takes the first cell found next to one of them. It
    /// walks the first MP steps of the path, without stopping at the target. Returns whether it walked.
    fn move_autour(&mut self, grid: &Grid, id: i64, target: i64, n: u32, out: &mut Vec<ServerMessage>) -> bool {
        let (Some(me), Some(t)) =
            (self.fighters.iter().find(|f| f.id == id), self.fighters.iter().find(|f| f.id == target))
        else {
            return false;
        };
        let (from, mp, target_cell) = (me.cell, me.mp, t.cell);
        if mp <= 0 || is_next_to(grid, from, target_cell) {
            return false;
        }
        let mut goal = self.nearest_cell_around_ga(grid, target_cell, from, &[]);
        if goal == -1 {
            for foe in self.foes_low_life_first(id) {
                let c = self.nearest_cell_around_ga(grid, self.cell_of(foe), from, &[]);
                if c != -1 {
                    goal = c;
                    break;
                }
            }
        }
        if goal == -1 {
            return false;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, -1), max_steps: None };
        let Some(path) = find_path(grid, from, goal, &options) else { return false };
        let steps: Vec<i32> = path.into_iter().take(mp as usize).collect();
        self.walk_steps(grid, id, n, out, steps)
    }

    /// The turn of the Chafer `id` (IA 100, spec 44 §77): its steps while the count lasts and it does not stop. The
    /// The game builds a new Chafer each turn, so its flag, target and count start over here.
    fn chafer_turn(&mut self, grid: &Grid, table: &SpellTable, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        let mut state = ChaferState { flag: 0, target: None, stop: false };
        let mut count = CHAFER_COUNT;
        let mut step = 0u64;
        while !state.stop && count > 0 && self.fighters.iter().any(|f| f.id == id && f.life > 0) {
            step += 1;
            if let Some(reset) = self.chafer_step(grid, table, id, n, step, &mut state, out) {
                count = reset;
            }
            count -= 1;
        }
    }

    /// One step of the Chafer `id` (spec 44 §77). Without a target it walks away from its foes and keeps
    /// its flag. With one, it runs the phase of the flag, then `flag++`. Returns the count the step sets, or None.
    /// `step` and `n` make the draws of the step: the same fight gives the same choices.
    #[allow(clippy::too_many_arguments)]
    fn chafer_step(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        step: u64,
        state: &mut ChaferState,
        out: &mut Vec<ServerMessage>,
    ) -> Option<u8> {
        let seed = CHAFER_SALT ^ ((id as u64) << 32) ^ (u64::from(n) << 8) ^ step;
        let friend = self.nearest_friend(grid, id);
        let enemy = self.nearest_foe(grid, id);
        // the friend is the target one time in three, when there is one; otherwise the nearest foe
        if state.target.is_none() {
            state.target = if friend.is_some() && one_in(seed, 3) { friend } else { enemy };
        }
        let mut reset = None;
        match state.target {
            None => {
                let steps = self.far_from_foes(grid, id);
                self.walk_steps(grid, id, n, out, steps);
            }
            Some(target) => {
                reset = self.chafer_phase(grid, table, id, n, seed, target, (friend, enemy), state, out);
                state.flag = state.flag.saturating_add(1);
            }
        }
        if self.fighters.iter().any(|f| f.id == id && f.ap == 0 && f.mp == 0) {
            state.stop = true;
        }
        reset
    }

    /// The phase `state.flag` of the Chafer `id` on its `target` (the `switch`, spec 44 §77). Returns the
    /// count the phase sets (4 when it starts over), or None.
    #[allow(clippy::too_many_arguments)]
    fn chafer_phase(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        seed: u64,
        target: i64,
        (friend, enemy): (Option<i64>, Option<i64>),
        state: &mut ChaferState,
        out: &mut Vec<ServerMessage>,
    ) -> Option<u8> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (team, my_cell, spells) = (me.team, me.cell, me.spells.clone());
        match state.flag {
            -1 => {
                // the buff of itself
                if let Some(spell) = self.get_buff_spell(grid, table, id, id) {
                    self.try_cast_at(grid, table, id, my_cell, spell, n, out);
                }
                None
            }
            0 => {
                // a foe next to it (one to three of them, `returnNull`): it walks round the target; else it walks to it
                if self.enemy_fighter_around(grid, my_cell, team, true).is_some() {
                    self.move_autour(grid, id, target, n, out);
                } else if !self.move_near(grid, id, target, n, out) {
                    // nothing moved, so the cell is still the one of the friend test
                    if let Some(friend) = friend {
                        if diagonal_steps(grid, my_cell, self.cell_of(friend)) > 1 {
                            state.target = enemy;
                            state.flag = -1;
                            return Some(CHAFER_COUNT);
                        }
                    }
                }
                None
            }
            1..=3 => {
                let target_cell = self.cell_of(target);
                let best = self.best_spell_for_target(grid, table, id, target_cell, &spells);
                let launched = match best {
                    Some(spell) if self.try_cast_at(grid, table, id, target_cell, spell, n, out) => Some(spell),
                    _ => None,
                };
                match launched {
                    Some((spell, level)) => {
                        let per_target = table.level(spell, level).map_or(0, |l| l.per_target);
                        state.flag = -1;
                        if per_target == 1 {
                            // one launch per target: the next one goes to another foe round the Chafer, if there is one
                            let mut foes = self.enemy_fighter_around(grid, my_cell, team, false).unwrap_or_default();
                            foes.retain(|&f| f != target);
                            state.target = if foes.is_empty() {
                                if Some(target) == friend {
                                    enemy
                                } else {
                                    friend
                                }
                            } else {
                                Some(foes[(roll(seed, 1) % foes.len() as u64) as usize])
                            };
                        } else {
                            state.target = None;
                        }
                        Some(CHAFER_COUNT)
                    }
                    None => {
                        if !self.move_near(grid, id, target, n, out) {
                            state.stop = true;
                        }
                        None
                    }
                }
            }
            _ => None,
        }
    }

    /// for the monster `id` (spec 44 §77): casts `spell` (spell and level) at `cell` when the monster
    /// may cast it there now (`may_cast_at`), and returns whether it cast. A failed cast is a cast, as the game's 0.
    #[allow(clippy::too_many_arguments)]
    fn try_cast_at(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        cell: i32,
        (spell, level): (u32, u8),
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let Some(l) = table.level(spell, level) else { return false };
        if !self.may_cast_at(grid, id, spell, l, cell) {
            return false;
        }
        self.launch_at(grid, id, spell, level, l, cell, n, out);
        true
    }

    /// Casts the heal `(spell, level, ap)` of fighter `id` on `target` at `cell`: the cast, its effects and the AP paid.
    /// Shared by the IA 2 heal and by `heal_if_possible` (spec 44 §15).
    #[allow(clippy::too_many_arguments)]
    fn cast_heal(
        &mut self,
        grid: &Grid,
        id: i64,
        target: i64,
        cell: i32,
        (spell, level): (u32, u8),
        l: &SpellLevel,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        let ap = l.ap;
        if let Some(f) = self.fighter_mut(id) {
            f.ap -= ap;
        }
        let seed = (u64::from(spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
        // the failure and the critical of the level (spec 43, volta 6), as the monster's damage cast
        if one_in(seed ^ FAILURE_SALT, i64::from(l.outcome.failure_rate)) {
            out.push(game(Some(n), FightAction::SpellFailed { caster: id, spell }));
            out.push(game(Some(n), FightAction::Ap { target: id, delta: -ap }));
            return;
        }
        let critical = one_in(seed ^ CRITICAL_SALT, i64::from(l.outcome.critical_rate));
        let critical_level;
        let shown = if critical {
            critical_level = l.critical_level();
            &critical_level
        } else {
            l
        };
        let cast = |critical: bool| FightAction::SpellCast {
            caster: id,
            spell,
            cell: CellId(cell as u16),
            animation: l.outcome.sprite,
            level,
            critical,
            infos: l.outcome.sprite_infos.clone(),
        };
        out.push(game(Some(n), cast(false)));
        if critical {
            out.push(game(Some(n), cast(true)));
        }
        for e in &shown.effects {
            out.extend(self.apply_effect(grid, id, target, cell, e, spell, seed, n));
        }
        out.push(game(Some(n), FightAction::Ap { target: id, delta: -ap }));
        self.record_monster_cast(id, spell, cell, l.cooldown);
    }

    /// The best heal spell of fighter `me` for a target at `cell`: a spell of type 3 whose effects are all heals (effect
    /// 108, the game's), that its AP pays and whose range holds the distance. Its influence is 100 per
    /// middle value of the heal (ours: the mean of min and max). The first of the best ones wins, as in the game.
    fn best_heal(&self, grid: &Grid, table: &SpellTable, me: &Fighter, cell: i32) -> Option<(u32, u8)> {
        let mut best: Option<((u32, u8), i64)> = None;
        for (spell, level) in spells_in_game_order(&me.spells) {
            let Some(l) = table.level(spell, level) else { continue };
            // the heals are the spells of type 3 (spec 44 §28 and §34); their influence still ranks them (spec 44 §15)
            if table.spell_type(spell) != Some(3)
                || l.ap > me.ap
                || !self.reach_ok(grid, me.id, me.cell, cell, l)
                || !self.monster_may_launch(me.id, spell, l, Some(cell))
            {
                continue;
            }
            let influence = heal_influence(&l.effects);
            if influence > 0 && best.is_none_or(|(_, b)| influence > b) {
                best = Some(((spell, level), influence));
            }
        }
        best.map(|(s, _)| s)
    }

    /// IA 2 and Lapino, the heal rule (spec 44 §15). With `auto_self`, the fighter heals itself when its
    /// life share is under `limit` and under 95 percent. Otherwise it heals the living ally with the lowest share under
    /// `limit` and under 95 that a heal spell reaches (the next one must be lower than the last one chosen, as in the
    /// game). Ours: the spell is the best one of `best_heal`. True when it healed (the game returns 0 then).
    #[allow(dead_code, clippy::too_many_arguments)] // the first caller is the Lapino IA (spec 44 §15); the tests use it now
    fn heal_if_possible(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        auto_self: bool,
        limit: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let Some(me) = self.fighters.iter().find(|f| f.id == id).cloned() else { return false };
        if me.life <= 0 || me.max_life <= 0 {
            return false;
        }
        let share = |f: &Fighter| f.life * 100 / f.max_life;
        let (target, cell, heal) = if auto_self {
            let s = share(&me);
            if s >= limit || s >= 95 {
                return false;
            }
            let Some(heal) = self.best_heal(grid, table, &me, me.cell) else { return false };
            (id, me.cell, heal)
        } else {
            let mut low = limit;
            let mut chosen = None;
            let mut allies: Vec<&Fighter> =
                self.fighters.iter().filter(|f| f.team == me.team && f.id != id && f.life > 0).collect();
            allies.sort_by_key(|f| f.id);
            for ally in allies {
                let s = share(ally);
                if s >= low || s >= 95 {
                    continue;
                }
                if let Some(heal) = self.best_heal(grid, table, &me, ally.cell) {
                    low = s;
                    chosen = Some((ally.id, ally.cell, heal));
                }
            }
            let Some(chosen) = chosen else { return false };
            chosen
        };
        let Some(l) = table.level(heal.0, heal.1) else { return false };
        self.cast_heal(grid, id, target, cell, (heal.0, heal.1), l, n, out);
        true
    }

    /// The summon of IA 2 and IA 3 (spec 44 §9 and §32, phase 1): while it has room for another
    /// summon, it summons with its first summon spell that can be cast on a free cell. The cell is next to the monster
    /// when the spell reaches one cell only, else next to a foe, the foes by path length. True when it acted (a summon, or
    /// a failure that spent the AP). Ours: the cell is drawn among the free ones (spec 44 §37, `summon_items`), and
    /// the room is `summon_limit`, our rule.
    fn summon_step(&mut self, grid: &Grid, table: &SpellTable, id: i64, n: u32, out: &mut Vec<ServerMessage>) -> bool {
        let alive = self.fighters.iter().filter(|f| f.summoner == Some(id) && f.life > 0).count() as i64;
        if alive >= self.summon_limit(id) {
            return false;
        }
        for (spell, level, cell) in self.summon_items(grid, table, id, n) {
            let Some(l) = table.level(spell, level) else { continue };
            let seed = (u64::from(spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
            // the failure (spec 43, volta 8): nothing is summoned and nothing recorded; the AP are spent
            if one_in(seed ^ FAILURE_SALT, i64::from(l.outcome.failure_rate)) {
                if let Some(f) = self.fighter_mut(id) {
                    f.ap -= l.ap;
                }
                out.push(game(Some(n), FightAction::SpellFailed { caster: id, spell }));
                out.push(game(Some(n), FightAction::Ap { target: id, delta: -l.ap }));
                return true;
            }
            // a critical summons with the critical effect 181 when the level has one; without it, nothing is summoned
            let critical = one_in(seed ^ CRITICAL_SALT, i64::from(l.outcome.critical_rate));
            let critical_level;
            let shown = if critical {
                critical_level = l.critical_level();
                &critical_level
            } else {
                l
            };
            let summoned = match shown.effects.iter().find(|e| e.id == spells::SUMMON_EFFECT).cloned() {
                Some(effect) => self.summon_effect(id, &effect, cell, seed),
                None => Vec::new(),
            };
            if summoned.is_empty() && !critical {
                continue;
            }
            self.record_launch(id, spell, None, l.cooldown);
            if let Some(f) = self.fighter_mut(id) {
                f.ap -= l.ap;
            }
            let cast = |critical: bool| FightAction::SpellCast {
                caster: id,
                spell,
                cell: CellId(cell as u16),
                animation: l.outcome.sprite,
                level,
                critical,
                infos: l.outcome.sprite_infos.clone(),
            };
            out.push(game(Some(n), cast(false)));
            if critical {
                out.push(game(Some(n), cast(true)));
            }
            out.push(game(Some(n), FightAction::Ap { target: id, delta: -l.ap }));
            out.extend(summoned);
            return true;
        }
        false
    }

    /// The summon list of IA 2 and IA 3 (spec 44 §9 and §37): for each foe in path order, each
    /// spell with effect 181 that the rules accept from the monster's cell towards the foe. The summon cell is drawn among
    /// the free cells next to the anchor (the monster for a reach of 1 or less, else the foe), and the drawn cell must pass
    /// the reach and the AP; a spell of reach 1 or less goes to the front. Ours: the draw is a seeded pick (same odds as
    /// the game's random order of the directions, spec 44 §22).
    fn summon_items(&self, grid: &Grid, table: &SpellTable, id: i64, n: u32) -> Vec<(u32, u8, i32)> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let (team, my_cell, spells) = (me.team, me.cell, me.spells.clone());
        let mut foes: Vec<(i32, i32)> = self
            .fighters
            .iter()
            .filter(|f| f.team != team && f.life > 0)
            .map(|f| (self.path_length(grid, id, f.id), f.cell))
            .collect();
        foes.sort();
        let occupied = self.occupied(id, id);
        let mut items = Vec::new();
        for &(_, foe) in &foes {
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if !l.effects.iter().any(|e| e.id == spells::SUMMON_EFFECT)
                    || !self.monster_may_launch(id, spell, l, Some(foe))
                    || !self.reach_ok(grid, id, my_cell, foe, l)
                {
                    continue;
                }
                let anchor = if l.max_range <= 1 { my_cell } else { foe };
                let free: Vec<i64> = (0..8u8)
                    .map(|d| grid.neighbor(anchor, d, true))
                    .filter(|&c| c >= 0 && c != my_cell && grid.walkable(c, true) && !occupied.contains(&c))
                    .map(i64::from)
                    .collect();
                let seed = (u64::from(spell) << 32)
                    ^ ((anchor as u64) << 16)
                    ^ ((foe as u64) << 40)
                    ^ u64::from(n)
                    ^ SUMMON_CELL_SALT;
                let Some(cell) = spells::pick(&free, seed) else { continue };
                let cell = cell as i32;
                if !self.may_cast_at(grid, id, spell, l, cell) {
                    continue;
                }
                if l.max_range <= 1 {
                    items.insert(0, (spell, level, cell));
                } else {
                    items.push((spell, level, cell));
                }
            }
        }
        items
    }

    /// The rules of a launch of monster `id` at `cell` (spec 43, volta 4 and the reach): its range and line of sight from
    /// where it stands, and the AP, wait and limits of `monster_may_launch`.
    fn may_cast_at(&self, grid: &Grid, id: i64, spell: u32, l: &spells::SpellLevel, cell: i32) -> bool {
        let my_cell = self.cell_of(id);
        self.reach_ok(grid, id, my_cell, cell, l)
            && direction_rules(grid, my_cell, cell, spell, l).is_ok()
            && self.monster_may_launch(id, spell, l, Some(cell))
    }

    /// The checks of a teleport of monster `id` to `cell` (spec 44 §70 and R9-OURS): the reach up to its maximum (the
    /// minimum is not checked, as in the game's) and the launch rules. The game's teleport has no sight or direction
    /// test. The landing cell comes from `tp_cell`, so it is within the reach already.
    fn teleport_may_cast_at(&self, grid: &Grid, id: i64, spell: u32, l: &SpellLevel, cell: i32) -> bool {
        let my_cell = self.cell_of(id);
        let (_, max) = self.spell_range(id, l);
        grid.distance(my_cell, cell) <= max && self.monster_may_launch(id, spell, l, Some(cell))
    }

    /// Casts the level `l` (`level` of `spell`) of monster `id` at `cell`, the rules already checked by the caller: the
    /// AP, the failure (`GA302`) or the cast with its critical, the effects (`apply_spell`) and the record of the launch
    /// (spec 43, volta 5; spec 44 §29).
    #[allow(clippy::too_many_arguments)] // the cast needs the grid, the caster, the spell, its level and cell, and the output
    fn launch_at(
        &mut self,
        grid: &Grid,
        id: i64,
        spell: u32,
        level: u8,
        l: &spells::SpellLevel,
        cell: i32,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) {
        if let Some(f) = self.fighter_mut(id) {
            f.ap -= l.ap;
        }
        let seed = (u64::from(spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
        // the failure and the critical of the level (spec 43, volta 5), as the character's cast
        if one_in(seed ^ FAILURE_SALT, i64::from(l.outcome.failure_rate)) {
            out.push(game(Some(n), FightAction::SpellFailed { caster: id, spell }));
            out.push(game(Some(n), FightAction::Ap { target: id, delta: -l.ap }));
            return;
        }
        let critical = one_in(seed ^ CRITICAL_SALT, i64::from(l.outcome.critical_rate));
        let critical_level;
        let shown = if critical {
            critical_level = l.critical_level();
            &critical_level
        } else {
            l
        };
        let mut effect_messages = self.cast_reveal(id, spell, n);
        effect_messages.extend(self.apply_spell(grid, id, cell, spell, shown, seed, n));
        self.record_monster_cast(id, spell, cell, l.cooldown);
        let cast = |critical: bool| FightAction::SpellCast {
            caster: id,
            spell,
            cell: CellId(cell as u16),
            animation: l.outcome.sprite,
            level,
            critical,
            infos: l.outcome.sprite_infos.clone(),
        };
        out.push(game(Some(n), cast(false)));
        if critical {
            out.push(game(Some(n), cast(true)));
        }
        out.extend(effect_messages);
        out.push(game(Some(n), FightAction::Ap { target: id, delta: -l.ap }));
    }

    /// The spells of monster `id` of the type `kind` in the table (spec 44 §28), in the monster's own order.
    fn ia1_spells(&self, table: &SpellTable, id: i64, kind: u8) -> Vec<(u32, u8)> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        spells_in_game_order(&me.spells)
            .into_iter()
            .filter(|&(spell, level)| table.level(spell, level).is_some() && table.spell_type(spell) == Some(kind))
            .collect()
    }

    /// The living fighters IA 1 looks at, shortest path first (spec 44 §29 and R10, 3): with `allies_only`, the fighters of
    /// the monster's team (itself included); else all of them. The hidden ones are left out. The path is from the monster and avoids the other fighters;
    /// no path counts 999, and the monster itself counts 0. Ties keep the fight's list order.
    fn ia1_ranked(&self, grid: &Grid, id: i64, allies_only: bool) -> Vec<i64> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let team = me.team;
        let mut ranked: Vec<(i32, i64)> = self
            .fighters
            .iter()
            .filter(|f| f.life > 0 && !is_hidden(f) && (!allies_only || f.team == team))
            .map(|f| (self.path_length(grid, id, f.id), f.id))
            .collect();
        ranked.sort_by_key(|&(d, _)| d);
        ranked.into_iter().map(|(_, goal)| goal).collect()
    }

    /// The length of the shortest path from monster `id` to fighter `goal`: 0 for itself, 999 when there is no path.
    fn path_length(&self, grid: &Grid, id: i64, goal: i64) -> i32 {
        let (from, target) = (self.cell_of(id), self.cell_of(goal));
        if from == target {
            return 0;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        find_path(grid, from, target, &options).map_or(999, |p| p.len() as i32)
    }

    /// The steps of the shortest path from monster `id` to fighter `goal` (spec 44 §60 and §61): the number of cells after
    /// the monster's own; None when there is no path.
    fn path_steps(&self, grid: &Grid, id: i64, goal: i64) -> Option<usize> {
        let (from, target) = (self.cell_of(id), self.cell_of(goal));
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        find_path(grid, from, target, &options).map(|p| p.len())
    }

    /// The cell a teleport of monster `id` on fighter `goal` lands on, with the reach `dist` of the spell (spec 44 §61 and
    /// §70). None when the foe is next to the monster, there is no path or
    /// no free cell. The path excludes the monster's own cell, so the first `dist` cells are the ones the game
    /// looks at. The last one without a fighter is the landing cell; a cell whose number equals the foe's fighter id is
    /// skipped too, as the game compares.
    fn tp_cell(&self, grid: &Grid, id: i64, goal: i64, dist: i32) -> Option<i32> {
        let (from, target) = (self.cell_of(id), self.cell_of(goal));
        if dist < 1 || grid.distance(from, target) == 1 {
            return None;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        let path = find_path(grid, from, target, &options)?;
        path.iter().take(dist as usize).copied().rfind(|&c| {
            i64::from(c) != goal && !self.fighters.iter().any(|f| f.life > 0 && f.cell == c && f.carried_by.is_none())
        })
    }

    /// The buff list of IA 1 (spec 44 §29): the high-priority casts on the allies (itself included, in path order), and
    /// when there are none, the low-priority walks towards a buff the monster can cast on an ally and then the cast.
    fn ia1_buff_items(&self, grid: &Grid, table: &SpellTable, id: i64) -> Vec<Ia1Item> {
        let Some(my_cell) = self.fighters.iter().find(|f| f.id == id).map(|f| f.cell) else { return Vec::new() };
        let spells = self.ia1_spells(table, id, 1);
        let ranked = self.ia1_ranked(grid, id, true);
        let mut high = Vec::new();
        for &goal in &ranked {
            let cell = self.cell_of(goal);
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if self.reach_ok(grid, id, my_cell, cell, l) && self.monster_may_launch(id, spell, l, Some(cell)) {
                    let item = Ia1Item::Cast { goal, spell, level };
                    // a buff of range 0 on the monster itself goes first (the game adds it to the front)
                    if goal == id && l.max_range == 0 {
                        high.insert(0, item);
                    } else {
                        high.push(item);
                    }
                }
            }
        }
        if !high.is_empty() {
            return high;
        }
        self.walk_cast_items(grid, table, id, &ranked, 1)
    }

    /// The low-priority items of the IA 1 and IA 2 lists (spec 44 §29 and §32): for each goal in order and each spell of
    /// type `kind` that the rules accept on the goal's cell, when a walk brings the monster into reach, the walk and then
    /// the cast.
    fn walk_cast_items(&self, grid: &Grid, table: &SpellTable, id: i64, goals: &[i64], kind: u8) -> Vec<Ia1Item> {
        let spells = self.ia1_spells(table, id, kind);
        let mut low = Vec::new();
        for &goal in goals {
            let cell = self.cell_of(goal);
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if self.monster_may_launch(id, spell, l, Some(cell)) && self.cast_path(grid, l, id, goal).is_some() {
                    low.push(Ia1Item::Walk { goal, spell, level });
                    low.push(Ia1Item::Cast { goal, spell, level });
                }
            }
        }
        low
    }

    /// The attack list of IA 1 (spec 44 §29, high priority only): on each fighter next to the monster, in path order, the
    /// attack spells of type 0 that reach it. A fighter of the monster's team is skipped when `friend` is on.
    fn ia1_attack_items(&self, grid: &Grid, table: &SpellTable, id: i64, friend: bool) -> Vec<Ia1Item> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let (team, my_cell) = (me.team, me.cell);
        let spells = self.ia1_spells(table, id, 0);
        let mut items = Vec::new();
        for goal in self.ia1_ranked(grid, id, false) {
            let Some(f) = self.fighters.iter().find(|f| f.id == goal) else { continue };
            if (friend && f.team == team) || grid.distance(my_cell, f.cell) != 1 {
                continue;
            }
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if self.may_cast_at(grid, id, spell, l, f.cell) {
                    items.push(Ia1Item::Cast { goal, spell, level });
                }
            }
        }
        items
    }

    /// The path a walk of monster `id` towards `goal` takes to bring `l` into reach (with the walk, spec 44
    /// §17). None when it has no MP, cannot pay `l`, already reaches `goal` from its cell, stands next to it, or has no path.
    fn cast_path(&self, grid: &Grid, l: &spells::SpellLevel, id: i64, goal: i64) -> Option<Vec<i32>> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let (from, mp, ap) = (me.cell, me.mp, me.ap);
        let target = self.cell_of(goal);
        if mp <= 0 || l.ap > ap || self.reach_ok(grid, id, from, target, l) || grid.distance(from, target) == 1 {
            return None;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        find_path(grid, from, target, &options)
    }

    /// Runs one item of an IA 1 list (spec 44 §29). True when it did its job: a launch that the rules accept, or a walk.
    fn ia1_do(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        item: Ia1Item,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        match item {
            Ia1Item::Cast { goal, spell, level } => {
                let Some(l) = table.level(spell, level) else { return false };
                let Some(cell) = self.attack_cell(grid, id, goal, spell, l) else { return false };
                if !self.may_cast_at(grid, id, spell, l, cell) {
                    return false;
                }
                self.launch_at(grid, id, spell, level, l, cell, n, out);
                true
            }
            Ia1Item::Walk { goal, spell, level } => {
                let Some(l) = table.level(spell, level) else { return false };
                self.move_to_cast(grid, l, id, goal, n, out)
            }
            Ia1Item::TeleportCast { spell, level, cell, .. } => {
                let Some(l) = table.level(spell, level) else { return false };
                if !self.teleport_may_cast_at(grid, id, spell, l, cell) {
                    return false;
                }
                self.launch_at(grid, id, spell, level, l, cell, n, out);
                true
            }
        }
    }

    /// Repeats the last cast of IA 1 on the same cell (spec 44 §27, "repeated launch"). True when the rules accept it,
    /// and then it is cast. A spell of 0 AP is never repeated: nothing would stop the repeat (spec 44 §29, choice b).
    fn ia1_repeat(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        saved: (u32, u8, i32),
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let (spell, level, cell) = saved;
        let Some(l) = table.level(spell, level) else { return false };
        if !self.may_cast_at(grid, id, spell, l, cell) {
            return false;
        }
        self.launch_at(grid, id, spell, level, l, cell, n, out);
        true
    }

    /// The attacks without walking of IA 2 (spec 44 §8 and §32, phase 3): on each living foe, in path order, the spells of
    /// type 0 that the rules accept from the cell the monster stands on.
    fn ia2_reach_items(&self, grid: &Grid, table: &SpellTable, id: i64) -> Vec<Ia1Item> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let (team, my_cell, mp) = (me.team, me.cell, me.mp);
        let spells = self.ia1_spells(table, id, 0);
        let mut items = Vec::new();
        for goal in self.ia1_ranked(grid, id, false) {
            let Some(f) = self.fighters.iter().find(|f| f.id == goal) else { continue };
            if f.team == team {
                continue;
            }
            let foe = f.cell;
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                let effects = |kind: u32| l.effects.iter().filter(|e| e.id == kind).count();
                // a line spell and a teleport (spec 44 §60 and §61) only enter when the foe is out of walking reach
                if effects(LINE_EFFECT) == 1 || effects(spells::TELEPORT_EFFECT) == 1 {
                    // the game compares the size of its path minus one with the PM (spec 44 §70)
                    let out_of_reach =
                        self.path_steps(grid, id, goal).is_some_and(|steps| steps.saturating_sub(1) > mp as usize);
                    if !out_of_reach {
                        continue;
                    }
                    if effects(LINE_EFFECT) == 1 {
                        let in_line = sight::straight_direction(grid, my_cell, foe).is_some()
                            && grid.distance(my_cell, foe) <= l.max_range;
                        if in_line && self.may_cast_at(grid, id, spell, l, foe) {
                            // the game puts a line attack at the front of the list
                            items.insert(0, Ia1Item::Cast { goal, spell, level });
                        }
                    } else if let Some(cell) = self.tp_cell(grid, id, goal, l.max_range) {
                        if self.teleport_may_cast_at(grid, id, spell, l, cell) {
                            items.push(Ia1Item::TeleportCast { goal, spell, level, cell });
                        }
                    }
                    continue;
                }
                if self
                    .attack_cell(grid, id, goal, spell, l)
                    .is_some_and(|cell| self.may_cast_at(grid, id, spell, l, cell))
                {
                    items.push(Ia1Item::Cast { goal, spell, level });
                }
            }
        }
        items
    }

    /// The cell an attack of monster `id` on `goal` is launched at (spec 44 §41). A range-0
    /// spell on a foe is launched from the monster's own cell, and only when the foe is next to it and the rules accept
    /// the launch from there; otherwise there is no cell. Any other spell, and the monster itself, use the goal's cell.
    fn attack_cell(&self, grid: &Grid, id: i64, goal: i64, spell: u32, l: &SpellLevel) -> Option<i32> {
        let foe = self.cell_of(goal);
        if goal == id || l.max_range != 0 {
            return Some(foe);
        }
        let mine = self.cell_of(id);
        let launchable = grid.distance(mine, foe) == 1
            && self.reach_ok(grid, id, mine, mine, l)
            && self.monster_may_launch(id, spell, l, Some(mine));
        launchable.then_some(mine)
    }

    /// The heal list of IA 2 and IA 3 (spec 44 §35, phase 4). The candidates are the living fighters of the monster's team
    /// hurt below their maximum, itself included, in path order. High priority: the heal spells of type 3 that the rules
    /// accept from the monster's cell; a range-0 heal on the monster itself goes first. When that list is empty, the low
    /// one: a walk and then the cast for each candidate and heal spell that a walk brings into reach. Ours: the ties of
    /// the path order go by id, as in `ia1_ranked`.
    fn ia2_heal_items(&self, grid: &Grid, table: &SpellTable, id: i64) -> Vec<Ia1Item> {
        let spells = self.ia1_spells(table, id, 3);
        let hurt: Vec<i64> = self
            .ia1_ranked(grid, id, true)
            .into_iter()
            .filter(|&g| self.fighters.iter().any(|f| f.id == g && f.life < f.max_life))
            .collect();
        let mut high = Vec::new();
        for &goal in &hurt {
            let cell = self.cell_of(goal);
            for &(spell, level) in &spells {
                let Some(l) = table.level(spell, level) else { continue };
                if self.may_cast_at(grid, id, spell, l, cell) {
                    let item = Ia1Item::Cast { goal, spell, level };
                    if goal == id && l.max_range == 0 {
                        high.insert(0, item);
                    } else {
                        high.push(item);
                    }
                }
            }
        }
        if !high.is_empty() {
            return high;
        }
        self.walk_cast_items(grid, table, id, &hurt, 3)
    }

    /// The turn of IA 2 and IA 3 (spec 44 §31, §32 and §33): six phases in steps, starting at phase 0 with a count of 7.
    /// Phase 1 summons,
    /// 2 buffs, 3 attacks without walking, 4 heals (spec 44 §35), 5 attacks (walking when it must), 6 walks to the
    /// nearest foe (IA 2) or away from the foes (`retreat`, IA 3, spec 44 §33). A phase that acts is run again on the next step (its step leaves phase k-1 and count 8-k); one that
    /// does not act hands over to the next phase. A saved cast of phases 2 to 5 is repeated first when the rules accept
    /// it, and that repeat spends no step; a refused repeat forgets the target and the step ends. Ours: the loop guard
    /// [`IA1_STEP_CAP`] counts every iteration, and the state lasts this turn only.
    fn phased_turn(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
        retreat: bool,
    ) {
        let mut flag: u8 = 0;
        let mut count: u8 = 7;
        let mut saved: Option<(u32, u8, i32)> = None;
        let mut steps = 0;
        while count > 0 && steps < IA1_STEP_CAP {
            steps += 1;
            if let Some(last) = saved.take() {
                if self.ia1_repeat(grid, table, id, last, n, out) {
                    saved = Some(last);
                }
                continue;
            }
            let (ap, mp) = self.fighters.iter().find(|f| f.id == id).map_or((0, 0), |f| (f.ap, f.mp));
            // the phase the step leaves in the state, and the count it leaves
            let (mut next, mut next_count) = (flag, count);
            match flag {
                1 if ap > 0 => {
                    if self.summon_step(grid, table, id, n, out) {
                        next = 0;
                        next_count = 7;
                    }
                }
                2 | 3 | 5 if ap > 0 || (flag == 5 && mp > 0) => {
                    let items = match flag {
                        2 => self.ia1_buff_items(grid, table, id),
                        3 => self.ia2_reach_items(grid, table, id),
                        _ => {
                            let high = self.ia2_reach_items(grid, table, id);
                            if high.is_empty() {
                                let team = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.team);
                                let foes: Vec<i64> = self
                                    .ia1_ranked(grid, id, false)
                                    .into_iter()
                                    .filter(|&g| self.fighters.iter().any(|f| f.id == g && f.team != team))
                                    .collect();
                                self.walk_cast_items(grid, table, id, &foes, 0)
                            } else {
                                high
                            }
                        }
                    };
                    if let Some(&item) = items.first() {
                        if self.ia1_do(grid, table, id, item, n, out) {
                            match item {
                                Ia1Item::Cast { goal, spell, level } => {
                                    saved = Some((spell, level, self.cell_of(goal)))
                                }
                                Ia1Item::TeleportCast { spell, level, cell, .. } => saved = Some((spell, level, cell)),
                                Ia1Item::Walk { .. } => {}
                            }
                            next = flag - 1;
                            next_count = 8 - flag;
                        }
                    }
                }
                4 if ap > 0 => {
                    // a heal saves no target: only the attacks and the buffs are repeated (spec 44 §31 and §35)
                    if let Some(&item) = self.ia2_heal_items(grid, table, id).first() {
                        if self.ia1_do(grid, table, id, item, n, out) {
                            next = 3;
                            next_count = 4;
                        }
                    }
                }
                6 if mp > 0 => {
                    let walked = if retreat {
                        let steps = self.far_from_foes(grid, id);
                        self.walk_steps(grid, id, n, out, steps)
                    } else {
                        self.nearest_foe(grid, id).is_some_and(|foe| self.move_near(grid, id, foe, n, out))
                    };
                    let left = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.mp);
                    if walked && left > 0 {
                        next = 5;
                        next_count = 2;
                    }
                }
                _ => {}
            }
            flag = next.wrapping_add(1);
            count = next_count - 1;
        }
    }

    /// The turn of IA 1 (spec 44 §27 and §29): the four phases of the game, in steps. A step first repeats the saved
    /// cast when the rules accept it (it spends no step); else it runs the phase: 1 buff, 2 attack next to the monster,
    /// 3 walk to the nearest foe. The count is 4 at the start, reset by a cast or a walk (4 after a buff, 3 after an
    /// attack) and taken one by one; the turn ends at zero. Ours: the state lasts this turn only (spec 44 §27, pendência 6),
    /// and the loop guard [`IA1_STEP_CAP`] counts every iteration, repetitions included (spec 44 §29, choice c).
    fn ia1_turn(&mut self, grid: &Grid, table: &SpellTable, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        let mut flag: u8 = 0;
        let mut count: u8 = 4;
        let mut friend = false;
        let mut saved: Option<(u32, u8, i32)> = None;
        let mut steps = 0;
        while count > 0 && steps < IA1_STEP_CAP {
            steps += 1;
            if let Some(last) = saved {
                if self.ia1_repeat(grid, table, id, last, n, out) {
                    continue;
                }
                saved = None;
            }
            let ap = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.ap);
            let my_team = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.team);
            // the phase the step leaves in the state, and the count it leaves
            let (mut next, mut next_count) = (flag, count);
            match flag {
                1 if ap > 0 => {
                    if let Some(&item) = self.ia1_buff_items(grid, table, id).first() {
                        if self.ia1_do(grid, table, id, item, n, out) {
                            if let Ia1Item::Cast { goal, spell, level } = item {
                                saved = Some((spell, level, self.cell_of(goal)));
                            }
                            next = 0;
                            next_count = 4;
                        }
                    }
                }
                2 if ap > 0 => {
                    if let Some(&item) = self.ia1_attack_items(grid, table, id, friend).first() {
                        if self.ia1_do(grid, table, id, item, n, out) {
                            if let Ia1Item::Cast { goal, spell, level } = item {
                                let cell = self.cell_of(goal);
                                let empty_or_friend = self
                                    .fighters
                                    .iter()
                                    .find(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none())
                                    .is_none_or(|f| f.team == my_team);
                                friend |= empty_or_friend;
                                saved = Some((spell, level, cell));
                            }
                            next = 1;
                            next_count = 3;
                        }
                    }
                }
                3 => {
                    if let Some(foe) = self.nearest_foe(grid, id) {
                        self.move_near(grid, id, foe, n, out);
                    }
                }
                _ => {}
            }
            flag = next.wrapping_add(1);
            count = next_count - 1;
        }
    }

    /// The turn of monster `id`, by its AI (spec 44): IA 1, 2 and 3 run their phases and then walk into the range of
    /// their damage spell and cast it when they have the AP (`GA300`-like action from the monster, `GA<n>;<spell>`); the
    /// Lapino runs its own; any other AI number is the game's blank AI, which does nothing. A monster only hurts
    /// with its spells. Then the states and the end of the action sequence.
    fn monster_turn(&mut self, grid: &Grid, table: &SpellTable, id: i64, out: &mut Vec<ServerMessage>) {
        let n = self.next_action();
        let ia = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.ia);
        out.push(ServerMessage::ActionStarted(id));
        // a monster whose AI is not one of the ported ones plays the game's blank AI: it does nothing and its turn
        // ends (gives `Blank` to the AI numbers it does not know; ends the turn)
        // a clone has no monster grade in the game, so gives it the `Blocker` whatever its IA
        // number (spec 44 §81)
        let clone = self.fighters.iter().any(|f| f.id == id && f.clone);
        match ia {
            _ if clone => self.blocker_turn(grid, id, n, out),
            1 => self.ia1_turn(grid, table, id, n, out),
            2 => self.phased_turn(grid, table, id, n, out, false),
            3 => self.phased_turn(grid, table, id, n, out, true),
            LAPINO_IA => self.lapino_turn(grid, table, id, n, out),
            CHAFER_IA => self.chafer_turn(grid, table, id, n, out),
            _ => {}
        }
        out.push(self.states());
        out.push(ServerMessage::ActionFinishedBy { n: i64::from(n), id });
    }

    /// Walks the monster `id` along `steps` (cells next to each other, from where it stands): `GA<n>;1` and the MP spent.
    /// Nothing when there are no steps. The walk leaves its cell through the tackle of the foes next to it, as the
    /// character's walk does (spec 47 §21): a cut walk sends the tackle packets, does not move and returns false.
    fn walk_steps(&mut self, grid: &Grid, id: i64, n: u32, out: &mut Vec<ServerMessage>, steps: Vec<i32>) -> bool {
        let from = self.cell_of(id);
        if steps.is_empty() {
            return false;
        }
        if let Some(cut) = self.tackle_on_leaving(id, grid, from) {
            out.extend(cut);
            return false;
        }
        let Some(path) = compress(grid, from, &steps, true) else {
            return false;
        };
        let spent = steps.len() as i64;
        let last = steps[steps.len() - 1];
        let hidden = self.fighters.iter().any(|f| f.id == id && is_hidden(f));
        let breaks = self.leave_carrier(id);
        if let Some(f) = self.fighter_mut(id) {
            f.cell = last;
            f.mp -= spent;
        }
        self.drag_carried(id, last);
        let notice = MovePath::read(&format!("a{}{path}", encode_cell(CellId(from as u16)))).unwrap_or_default();
        // a hidden monster's path goes to nobody (spec 43 R11); its MP change still goes out
        if !hidden {
            out.push(ServerMessage::Movement { action: n, actor: id, path: notice });
        }
        out.extend(breaks);
        out.push(game(None, FightAction::Mp { target: id, delta: -spent }));
        true
    }

    /// The state of the AI of fighter `id` (the default when it has none).
    fn ia_state_of(&self, id: i64) -> IaState {
        self.fighters.iter().find(|f| f.id == id).map_or_else(IaState::default, |f| f.ia_state)
    }

    /// The turn of a clone `id` (`Blocker`, spec 44 §81): it walks next to its nearest foe, or round it while it has the
    /// move points (the count is 4 again each time it walks round), and never casts, as the game's is
    /// null for a clone. The phase starts at 0 each turn, as the game builds a new IA each turn. Ours: no time delays.
    fn blocker_turn(&mut self, grid: &Grid, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        let mut count = BLOCKER_STEPS;
        let mut flag: i32 = 0;
        while count > 0 {
            if let Some(foe) = self.nearest_foe(grid, id) {
                if flag == 0 && !self.move_near(grid, id, foe, n, out) && self.move_autour(grid, id, foe, n, out) {
                    count = BLOCKER_STEPS;
                    flag = -1;
                }
                flag += 1;
            }
            count -= 1;
        }
    }

    /// The turn of the Lapino `id` (IA 102, spec 44 §18): up to [`LAPINO_STEPS`] steps of its state machine. A step that
    /// acts sets the count again (3 or 4), as the game's `count`. Its state stays on the fighter from turn to turn.
    /// Ours: no time delays, and every turn starts with [`LAPINO_STEPS`].
    fn lapino_turn(&mut self, grid: &Grid, table: &SpellTable, id: i64, n: u32, out: &mut Vec<ServerMessage>) {
        let mut count = LAPINO_STEPS;
        while count > 0 && !self.ia_state_of(id).stop {
            if let Some(reset) = self.lapino_step(grid, table, id, n, out) {
                count = reset;
            }
            count -= 1;
        }
    }

    /// One step of the Lapino `id` (spec 44 §18). Without a friend it walks away from its foes and keeps
    /// its phase. With a friend it runs the phase: 0 buffs the friend, 1 and 2 heal, 3 walks away. Returns the count
    /// the step sets, or `None` when it keeps the count.
    fn lapino_step(
        &mut self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> Option<u8> {
        let Some(friend) = self.nearest_friend_no_summon(grid, id) else {
            let steps = self.far_from_foes(grid, id);
            self.walk_steps(grid, id, n, out, steps);
            return None;
        };
        let state = self.ia_state_of(id);
        let friend_cell = self.cell_of(friend);
        let mut flag = state.flag;
        let mut stop = false;
        let mut reset = None;
        match flag {
            0 => {
                if let Some((spell, level)) = self.lapino_buff(table, id, friend) {
                    if let Some(l) = table.level(spell, level) {
                        if self.move_to_cast(grid, l, id, friend, n, out) {
                            reset = Some(4);
                            flag = -1;
                        } else if self.reaches_from(grid, id, friend_cell, l) {
                            self.cast_heal(grid, id, friend, friend_cell, (spell, level), l, n, out);
                        }
                    }
                }
            }
            1 | 2 => {
                let me = self.fighters.iter().find(|f| f.id == id).cloned();
                let heal = me.as_ref().and_then(|m| self.best_heal(grid, table, m, friend_cell));
                if let (Some(heal), Some(hl)) = (heal, heal.and_then(|(s, l)| table.level(s, l))) {
                    if hl.max_range == 0 {
                        let my_cell = self.cell_of(id);
                        self.cast_heal(grid, id, id, my_cell, (heal.0, heal.1), hl, n, out);
                        reset = Some(4);
                        flag = 0;
                    } else if self.move_to_cast(grid, hl, id, friend, n, out)
                        || self.heal_if_possible(grid, table, id, false, 95, n, out)
                    {
                        // Walked to heal, or healed the ally: the count is 3 and the phase goes back to 0.
                        reset = Some(3);
                        flag = 0;
                    } else if self.heal_if_possible(grid, table, id, true, 95, n, out) {
                        stop = true;
                    }
                }
            }
            3 => {
                let steps = self.far_from_foes(grid, id);
                self.walk_steps(grid, id, n, out, steps);
            }
            _ => {}
        }
        // The game adds one to the phase after every step that has a friend (a buff that walked goes -1 to 0).
        flag = flag.wrapping_add(1);
        if let Some(f) = self.fighter_mut(id) {
            f.ia_state = IaState { flag, stop: state.stop || stop };
        }
        reset
    }

    /// The buff the Lapino `id` gives its ally `friend` (spec 44 §38 and §65): among the buff levels of its spells, the one
    /// of the highest influence (it starts at -1500000 and the first of the best wins). No filter on
    /// the AP, the reach or a buff the ally already carries: the game does not check them here, and the step
    /// checks the cast after the choice, so a best buff that does not fit gives no cast and no other buff.
    /// The spells are walked in the game's order (spec 44 R10, 5a).
    fn lapino_buff(&self, table: &SpellTable, id: i64, friend: i64) -> Option<(u32, u8)> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let same_team = self.fighters.iter().find(|f| f.id == friend).is_some_and(|f| f.team == me.team);
        let mut influence = -1_500_000;
        let mut best = None;
        for (spell, level) in spells_in_game_order(&me.spells) {
            let Some(l) = table.level(spell, level) else { continue };
            // the buffs of an ally are the spells of type 1 (spec 44 §28 and §34)
            if table.spell_type(spell) != Some(1) {
                continue;
            }
            let i = buff_influence(&l.effects, same_team);
            if influence < i {
                influence = i;
                best = Some((spell, level));
            }
        }
        best
    }

    ///, the monster branch (spec 44 §50): the type 1 spell of `id` with the most influence on `target`, among
    /// those that may be cast at the target's cell now. Strict `>` from -1 500 000: a negative influence can still be chosen,
    /// and the first of equal ones wins. The collector branch is not ported.
    fn get_buff_spell(&self, grid: &Grid, table: &SpellTable, id: i64, target: i64) -> Option<(u32, u8)> {
        let me = self.fighters.iter().find(|f| f.id == id)?;
        let target_cell = self.cell_of(target);
        let same_team = self.fighters.iter().find(|f| f.id == target).is_some_and(|f| f.team == me.team);
        let mut influence = -1_500_000;
        let mut best = None;
        for (spell, level) in spells_in_game_order(&me.spells) {
            let Some(l) = table.level(spell, level) else { continue };
            if table.spell_type(spell) != Some(1) {
                continue;
            }
            let i = buff_influence(&l.effects, same_team);
            if influence < i && self.may_cast_at(grid, id, spell, l, target_cell) {
                influence = i;
                best = Some((spell, level));
            }
        }
        best
    }

    ///, the damage branch (spec 44 §50): the damage spell (type 0) of `id` to cast at `cell`
    /// with the best influence, plus up to two more damage spells that fit in the monster's AP. Copies the game's three
    /// loops, including its quirk: the result is always the spell of the outer loop that set the best value, not the spell
    /// of the combination. The AP is the fighter's `max_ap` (the game uses the model's AP; spec 44 §50).
    fn best_spell_for_target(
        &self,
        grid: &Grid,
        table: &SpellTable,
        id: i64,
        cell: i32,
        list: &[(u32, u8)],
    ) -> Option<(u32, u8)> {
        let pa = self.fighters.iter().find(|f| f.id == id)?.max_ap;
        // (spell, level, AP, influence) of each damage spell that may be cast there and has an influence
        let usable: Vec<(u32, u8, i64, i64)> = list
            .iter()
            .filter_map(|&(spell, level)| {
                let l = table.level(spell, level)?;
                if table.spell_type(spell) != Some(0) || !self.may_cast_at(grid, id, spell, l, cell) {
                    return None;
                }
                let influence = get_influence(&l.effects);
                (influence != 0).then_some((spell, level, l.ap, influence))
            })
            .collect();
        let mut best = 0;
        let mut ss = None;
        for &(spell, level, ap, infl) in &usable {
            let mut infl1 = 0;
            let mut infl2 = 0;
            let mut used = [0_i64, 0];
            if infl > best {
                ss = Some((spell, level));
                used[0] = ap;
                infl1 = infl;
                best = infl1;
            }
            for &(_, _, ap2, infl_2) in &usable {
                if pa - used[0] < ap2 {
                    continue;
                }
                if infl1 + infl_2 > best {
                    ss = Some((spell, level));
                    used[1] = ap2;
                    infl2 = infl_2;
                    best = infl1 + infl2;
                }
                for &(_, _, ap3, infl_3) in &usable {
                    if pa - used[0] - used[1] >= ap3 && infl_3 + infl1 + infl2 > best {
                        ss = Some((spell, level));
                        best = infl_3 + infl1 + infl2;
                    }
                }
            }
        }
        ss
    }

    /// Whether fighter `id` can cast `l` at `cell` from where it stands: its AP pays, the distance is in the range and,
    /// when the level asks for it, the sight is clear (spec 44 R10, 2).
    fn reaches_from(&self, grid: &Grid, id: i64, cell: i32, l: &spells::SpellLevel) -> bool {
        self.fighters
            .iter()
            .find(|f| f.id == id)
            .is_some_and(|me| me.ap >= l.ap && self.reach_ok(grid, id, me.cell, cell, l))
    }

    /// Walks monster `id` towards fighter `goal` until its spell `spell` reaches the goal (with
    ///, spec 44 §17). Nothing when it has no MP, cannot pay the spell, already reaches the goal from its cell,
    /// stands next to the goal, or has no way there. Otherwise it walks the shortest path, cut at the first cell where
    /// the spell reaches or at its MP. The reach is the one of `reach_ok`, sight included (spec 44 R10, 2).
    /// Returns whether it walked.
    #[allow(dead_code)] // the first caller is the Lapino IA (spec 44 §17); the tests use it now
    fn move_to_cast(
        &mut self,
        grid: &Grid,
        l: &spells::SpellLevel,
        id: i64,
        goal: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
    ) -> bool {
        let Some(path) = self.cast_path(grid, l, id, goal) else { return false };
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return false };
        let (mp, ap) = (me.mp as usize, me.ap);
        let target = self.cell_of(goal);
        let reaches = |c: i32| l.ap <= ap && self.reach_ok(grid, id, c, target, l);
        // The game stops on the first cell where the spell reaches, inside the MP; else on the last cell the MP covers.
        let mut last = path.len().min(mp);
        if let Some(i) = path.iter().take(mp).position(|&c| reaches(c)) {
            last = i + 1;
        }
        self.walk_steps(grid, id, n, out, path[..last].to_vec())
    }

    /// The fighter `id` walks on its MP along the shortest path to `goal` and stops on the first cell next to it
    /// (spec 44 §20). Nothing happens when it already stands next to `goal`, has no MP, or has no
    /// path. The game also computes a cell around the goal, but never uses it, so it is not ported. Ours: the
    /// other living fighters are obstacles and the goal's own cell stays free for the path.
    fn move_near(&mut self, grid: &Grid, id: i64, goal: i64, n: u32, out: &mut Vec<ServerMessage>) -> bool {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return false };
        let (from, mp) = (me.cell, me.mp);
        let target = self.cell_of(goal);
        if mp <= 0 || grid.distance(from, target) == 1 {
            return false;
        }
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, goal), max_steps: None };
        let Some(path) = find_path(grid, from, target, &options) else { return false };
        let mut steps = Vec::new();
        for c in path.into_iter().take(mp as usize) {
            steps.push(c);
            if grid.distance(c, target) == 1 {
                break;
            }
        }
        self.walk_steps(grid, id, n, out, steps)
    }

    /// The cells the fighter `id` walks on its MP to get away from its foes (spec 44 §14). Each
    /// step takes the diagonal neighbour that leaves the most of the ten nearest foes farther away than the fighter
    /// stands now; no such neighbour, no step. The walk goes along the shortest path to the last cell chosen, cut at
    /// the MP. Ours: the diagonals are the odd directions of `Grid::neighbor` in fight, and the border check is the
    /// one `neighbor` makes from the cell the step starts on. Empty when there is nothing to walk.
    fn far_from_foes(&self, grid: &Grid, id: i64) -> Vec<i32> {
        let Some(me) = self.fighters.iter().find(|f| f.id == id) else { return Vec::new() };
        let (team, start, mp) = (me.team, me.cell, me.mp.max(0) as usize);
        if mp == 0 {
            return Vec::new();
        }
        let mut foes: Vec<(i32, i32)> = self
            .fighters
            .iter()
            .filter(|f| f.team != team && f.life > 0)
            .map(|f| (grid.distance(start, f.cell), f.cell))
            .collect();
        foes.sort_unstable();
        foes.truncate(10);
        let occupied = self.occupied(id, id);
        let mut dest = start;
        let mut used = vec![start];
        for _ in 0..=mp {
            let depart = dest;
            let mut best = 0;
            for d in [1u8, 3, 5, 7] {
                let c = grid.neighbor(depart, d, true);
                if c < 0 || !grid.walkable(c, true) || occupied.contains(&c) || used.contains(&c) {
                    continue;
                }
                let farther = foes.iter().filter(|&&(dist, cell)| grid.distance(c, cell) > dist).count();
                if farther > best {
                    best = farther;
                    dest = c;
                }
            }
            used.push(dest);
        }
        if dest == start || !grid.walkable(dest, true) {
            return Vec::new();
        }
        let options = PathOptions { in_fight: true, occupied, max_steps: None };
        let Some(path) = find_path(grid, start, dest, &options) else { return Vec::new() };
        path.into_iter().take(mp).collect()
    }
}

/// The middle value of a jet, (spec 44 §38): `(1 + faces) / 2 * count + add`. Zero when the jet
/// does not read (the game's `catch`). Ours: the jet is the dice of the effect in `feiticos.txt`.
fn middle_jet(e: &spells::Effect) -> i64 {
    e.dice.as_ref().map_or(0, |d| (1 + d.faces) / 2 * d.count + d.add)
}

/// The influence of one effect for (spec 44 §38, the game's table). Effect 265 falls through to
/// 765 in the game, so it is -1000 as 765 is.
fn effect_influence(e: &spells::Effect) -> i64 {
    let mid = middle_jet(e);
    match e.id {
        5 => 500 * mid,
        77 | 84 => 1500 * mid,
        89 => 200 * mid,
        91..=95 => 150 * mid,
        96..=100 => 100 * mid,
        101 => 1000 * mid,
        106 => -900,
        111 => -1000 * mid,
        121 => -100 * mid,
        127 => 1000 * mid,
        128 => -1000 * mid,
        131 => 300 * mid,
        132 => 2000,
        138 => -50 * mid,
        150 => -2000,
        168 | 169 => 1000 * mid,
        210..=214 => -300 * mid,
        215..=219 => 300 * mid,
        265 | 765 | 786 => -1000,
        _ => 0,
    }
}

/// (spec 44 §38): the sum of the effects' influence, taken away when the caster and the target share a
/// team and added otherwise.
fn buff_influence(effects: &[spells::Effect], same_team: bool) -> i64 {
    effects.iter().map(|e| if same_team { -effect_influence(e) } else { effect_influence(e) }).sum()
}

/// The influence of a spell as a heal (spec 44 §15): 100 per middle value of each effect, and
/// zero when the spell has any effect that is not a heal (the game counts only pure heals). The middle of a jet is
/// the game's: `((1 + faces) / 2) * count + add`. Without dice (no jet in the pack) it is the mean of `min` and `max`
/// (ours, pending: spec 44 R9-OURS).
fn heal_influence(effects: &[spells::Effect]) -> i64 {
    if effects.is_empty() || effects.iter().any(|e| e.id != spells::HEAL_EFFECT) {
        return 0;
    }
    effects
        .iter()
        .map(|e| {
            let middle = match &e.dice {
                Some(d) => ((1 + d.faces) / 2) * d.count + d.add,
                None => (e.min + e.max) / 2,
            };
            100 * middle
        })
        .sum()
}

/// The maximum of a jet: `count` times `faces`, plus `add` (spec 44 §48). Zero without a jet.
fn max_jet(e: &spells::Effect) -> i64 {
    e.dice.as_ref().map_or(0, |d| d.count * d.faces + d.add)
}

/// of the game (spec 44 §46 and §48): the damage influence of a spell, summed over its effects. Not
/// the table of (`effect_influence`). Only the effects' jets count; no fight is passed.
fn get_influence(effects: &[spells::Effect]) -> i64 {
    effects
        .iter()
        .map(|e| match e.id {
            91..=100 => 500 * middle_jet(e),
            101 => 1000 * max_jet(e),
            168 => 1500 * max_jet(e),
            950 => 2500,
            _ => middle_jet(e),
        })
        .sum()
}

/// Most fighters of a team, and most characters of a group that shares a fight (the game caps the share at 8).
pub const TEAM_MAX: usize = 8;

/// Why a character cannot join a fight that is already on (`GA903`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinRefusal {
    /// The fight is not on the joiner's map, so it cannot be seen from there.
    OtherMap,
    /// The fight started (someone pressed ready); only the placement phase accepts joiners.
    Started,
    /// Team 0 already has `TEAM_MAX` fighters.
    TeamFull,
}

/// Whether a character may join a fight: a fight already started refuses it first, then a full team (the game's
/// order, spec 44 R10). The map check comes last: the game's join request carries no map, so it is a guard of this
/// server and not a rule of the game (pending, spec 44 R10). None when it may join.
pub fn join_refusal(started: bool, team_size: usize, same_map: bool) -> Option<JoinRefusal> {
    if started {
        Some(JoinRefusal::Started)
    } else if team_size >= TEAM_MAX {
        Some(JoinRefusal::TeamFull)
    } else if !same_map {
        Some(JoinRefusal::OtherMap)
    } else {
        None
    }
}

/// Turn order of a fight with several characters: by initiative, highest first. On a tie the characters play before the
/// monsters, and between equals the order of the lists (characters first, then monsters). `heroes` and `monsters` are
/// (fighter id, initiative).
pub fn turn_order(heroes: &[(i64, i64)], monsters: &[(i64, i64)]) -> Vec<i64> {
    let mut all: Vec<(i64, i64, bool)> = heroes
        .iter()
        .map(|&(id, initiative)| (id, initiative, false))
        .chain(monsters.iter().map(|&(id, initiative)| (id, initiative, true)))
        .collect();
    // Stable sort: equal keys keep the order built above.
    all.sort_by_key(|&(_, initiative, is_monster)| (std::cmp::Reverse(initiative), is_monster));
    all.into_iter().map(|(id, _, _)| id).collect()
}

/// Experience of each winner of a group fight, in the order of `winners` (their levels). A reading of
/// of the game (read only, our own words): each winner gets
/// `(1 + wisdom/100) * (1 + rapport) * group_factor * group_xp / n`, where wisdom = level / 2 (no wisdom stat yet), the
/// bonus of the game is 1 (our value), and `n` is the number of winners (at most `TEAM_MAX`). The rapport is 0.6 for
/// a single winner; otherwise the ratio of the levels of the losers to the levels of the winners: 1 when it is within
/// 0.9 to 1.1, its inverse when it is above 1, at least 0.01. No losers' levels (or no winner level) gives nothing.
/// `group_factor` is the same factor of `Fight::gain` (the monsters' level spread).
pub fn share_xp(group_xp: u64, group_factor: f64, winners: &[u32], losers_levels: u32) -> Vec<u64> {
    if winners.is_empty() {
        return Vec::new();
    }
    let winners_levels: u32 = winners.iter().sum();
    let rapport = if winners.len() == 1 {
        0.6
    } else if losers_levels == 0 || winners_levels == 0 {
        return vec![0; winners.len()];
    } else {
        let ratio = f64::from(losers_levels) / f64::from(winners_levels);
        if (0.9..=1.1).contains(&ratio) {
            1.0
        } else if ratio > 1.0 {
            (1.0 / ratio).max(0.01)
        } else {
            ratio.max(0.01)
        }
    };
    let size = winners.len().min(TEAM_MAX) as f64;
    winners
        .iter()
        .map(|&level| {
            let wisdom = f64::from(level) * 0.5;
            ((1.0 + wisdom / 100.0) * (1.0 + rapport) * group_factor * group_xp as f64 / size).floor() as u64
        })
        .collect()
}

#[cfg(test)]
mod group_rules_tests {
    use super::*;

    #[test]
    fn a_joiner_is_refused_after_the_start_then_when_the_team_is_full_then_from_another_map() {
        assert_eq!(join_refusal(true, 1, false), Some(JoinRefusal::Started), "the start comes before the map");
        assert_eq!(join_refusal(true, 1, true), Some(JoinRefusal::Started));
        assert_eq!(join_refusal(false, TEAM_MAX, false), Some(JoinRefusal::TeamFull), "the team comes before the map");
        assert_eq!(join_refusal(false, 1, false), Some(JoinRefusal::OtherMap));
        assert_eq!(join_refusal(false, TEAM_MAX, true), Some(JoinRefusal::TeamFull));
        assert_eq!(join_refusal(false, TEAM_MAX - 1, true), None);
        assert_eq!(join_refusal(false, 1, true), None);
    }

    #[test]
    fn characters_play_by_initiative_and_before_monsters_on_a_tie() {
        // Monster -2000 ties with hero 11: the hero plays first. Hero 10 is the fastest.
        let heroes = [(11, 50), (10, 90)];
        let monsters = [(-2000, 50), (-2001, 70)];
        assert_eq!(turn_order(&heroes, &monsters), vec![10, -2001, 11, -2000]);
    }

    #[test]
    fn between_two_characters_on_a_tie_the_list_order_holds() {
        assert_eq!(turn_order(&[(10, 40), (11, 40)], &[]), vec![10, 11]);
        assert_eq!(turn_order(&[], &[(-2000, 40), (-2001, 40)]), vec![-2000, -2001]);
    }

    #[test]
    fn a_single_winner_gets_the_share_of_one_alone() {
        // (1 + 5/100) * 1.6 * 1000 = 1680, floating point may leave it a unit short.
        let [xp] = share_xp(1000, 1.0, &[10], 0)[..] else { panic!("one winner, one share") };
        assert!((1679..=1680).contains(&xp), "got {xp}");
    }

    #[test]
    fn two_winners_of_the_same_level_split_the_group_equally() {
        // rapport 10/20 = 0.5: (1 + 5/100) * 1.5 * 1000 / 2 = 787.5, floored.
        let shares = share_xp(1000, 1.0, &[10, 10], 10);
        assert_eq!(shares, vec![787, 787]);
    }

    #[test]
    fn a_higher_level_winner_gets_more_and_nothing_comes_without_losers_levels() {
        let shares = share_xp(1000, 1.0, &[20, 10], 15);
        assert!(shares[0] > shares[1], "{shares:?}");
        assert_eq!(share_xp(1000, 1.0, &[10, 10], 0), vec![0, 0]);
        assert!(share_xp(1000, 1.0, &[], 5).is_empty());
    }
}

#[cfg(test)]
mod tests {
    use crate::monsters::Look;
    /// The character of the end-of-fight tests: level 4, 100 experience at its level start, 500 at the next one.
    fn who() -> Who {
        Who { name: "Prova".into(), figure: 21, level: 4, xp_min: 100, xp: 250, xp_max: 500 }
    }

    use super::*;
    use retro_game::grid::{Grid, GridCell};

    fn grid() -> Grid {
        Grid { width: 15, height: 17, cells: vec![GridCell { active: true, movement: 2, ..Default::default() }; 510] }
    }

    /// Placement cells of the open grid: every cell but the edge.
    fn cells() -> Vec<i32> {
        placement_cells(&grid(), |_| false)
    }

    /// Invented sheets (not the data of the dump): monster 9001 (life 50, initiative 10) and 9002 (life 60, initiative 5),
    /// neither with spells.
    fn members() -> Vec<(u32, u8, Sheet)> {
        let sheet = |level, life, initiative| Sheet {
            look: Look::default(),
            level,
            life,
            ap: 6,
            mp: 3,
            initiative,
            resistances: [0; 7],
            characteristics: None,
            numbers: None,
            spells: Vec::new(),
            reward: Default::default(),
            drops: Vec::new(),
            ia: 1,
        };
        vec![(9001, 1, sheet(3, 50, 10)), (9002, 1, sheet(4, 60, 5))]
    }

    /// The character of the tests: 50 life, 6 AP and 3 MP.
    fn hero() -> Hero {
        Hero {
            life: 50,
            max_life: 50,
            ap: 6,
            mp: 3,
            prospecting: 100,
            stats: FightStats::default(),
            line: HeroLine::default(),
        }
    }

    /// A started fight whose monsters know spell 7, a melee spell of 4 neutral damage for 3 AP, and its table.
    fn started_with_a_melee_spell() -> (Grid, Fight, SpellTable) {
        let g = grid();
        let mut members = members();
        for m in &mut members {
            m.2.spells = vec![(7, 1)];
            // the AP of one spell: a repeat would cast again (spec 44 §29), and these tests want one cast
            m.2.ap = 3;
        }
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members, &cells()).unwrap();
        fight.set_ready(1, true);
        (g, fight, SpellTable::parse("7:1:3:1:1:0:100,4,4\n").unwrap().with_types("7:0\n").unwrap())
    }

    /// A started fight of the character (id 1, cell 200) against two monsters, its turn first.
    fn started() -> (Grid, Fight) {
        let g = grid();
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
        fight.set_ready(1, true);
        (g, fight)
    }

    /// A cell next to `from` in the fight grid.
    fn next_to(g: &Grid, from: i32) -> i32 {
        g.neighbor(from, 1, true)
    }

    fn set_cell(fight: &mut Fight, id: i64, cell: i32) {
        fight.fighters.iter_mut().find(|f| f.id == id).unwrap().cell = cell;
    }

    /// A direct hit without the reacting buffs: the damage of the roll, then the life taken (what the test needs).
    fn hit_of(fight: &mut Fight, caster: i64, target: i64, effect: u32, roll: i64) {
        let (raw, _) = fight.damage_before_hit(caster, target, effect, roll);
        fight.take_life(target, raw);
    }

    fn set_life(fight: &mut Fight, id: i64, life: i64) {
        fight.fighters.iter_mut().find(|f| f.id == id).unwrap().life = life;
    }

    /// The `GA;102` of a refused cast with a message (spec 43, volta 4): the caster's AP change of `-0`.
    fn zero_ap(caster: i64) -> ServerMessage {
        ServerMessage::GameAction { action: None, kind: 102, fields: vec![caster.to_string(), format!("{caster},-0")] }
    }

    fn life_of(fight: &Fight, id: i64) -> i64 {
        fight.fighters.iter().find(|f| f.id == id).unwrap().life
    }

    const MONSTER: i64 = FIRST_MONSTER_ID;

    #[test]
    fn the_character_starts_on_its_cell_and_the_team_has_its_cells_first() {
        let fight = Fight::new(&grid(), 1, 200, 150, hero(), &members(), &cells()).unwrap();
        assert_eq!(fight.places[0][0], 200);
        assert!(fight.places[0].len() <= PLACES_PER_TEAM);
        assert!(fight.places[1].iter().all(|c| !fight.places[0].contains(c)), "teams share a cell");
        assert_eq!(fight.fighters[0].cell, 200);
        assert_eq!((fight.fighters[0].life, fight.fighters[0].ap, fight.fighters[0].mp), (50, 6, 3));
    }

    #[test]
    fn monsters_take_a_cell_of_the_second_team_with_the_life_of_their_sheet() {
        let fight = Fight::new(&grid(), 1, 200, 150, hero(), &members(), &cells()).unwrap();
        let monsters: Vec<_> = fight.fighters[1..].iter().map(|f| (f.id, f.team, f.life, f.cell)).collect();
        assert_eq!(monsters.len(), 2);
        assert_eq!(monsters[0], (FIRST_MONSTER_ID, 1, 50, fight.places[1][0]));
        assert_eq!(monsters[1], (FIRST_MONSTER_ID - 1, 1, 60, fight.places[1][1]));
    }

    #[test]
    fn no_members_or_no_cell_for_the_second_team_is_no_fight() {
        assert!(Fight::new(&grid(), 1, 200, 150, hero(), &[], &cells()).is_none());
        assert!(Fight::new(&grid(), 1, 200, 150, hero(), &members(), &[200]).is_none());
    }

    #[test]
    fn placing_moves_the_character_inside_its_team_only() {
        let mut fight = Fight::new(&grid(), 1, 200, 150, hero(), &members(), &cells()).unwrap();
        let mine = fight.places[0][1];
        assert_eq!(fight.place(1, mine), Some(ServerMessage::FightCells(vec![(1, CellId(mine as u16))])));
        assert_eq!(fight.cells()[&1], mine);
        assert_eq!(fight.place(1, fight.places[1][0]), None, "other team's cell");
        let monster_cell = fight.places[1][0];
        assert_eq!(fight.place(1, monster_cell), None, "cell of a monster");
    }

    #[test]
    fn ready_starts_the_fight_once_and_nothing_moves_after() {
        let mut fight = Fight::new(&grid(), 1, 200, 150, hero(), &members(), &cells()).unwrap();
        assert_eq!(fight.set_ready(1, false), vec![ServerMessage::FighterReady { ready: false, id: 1 }]);
        let started = fight.set_ready(1, true);
        assert_eq!(started[0], ServerMessage::FighterReady { ready: true, id: 1 });
        assert!(matches!(started[1], ServerMessage::FightCells(_)));
        assert_eq!(started[2], ServerMessage::FightStarted);
        assert_eq!(started[3], ServerMessage::TurnOrder(vec![1, FIRST_MONSTER_ID, FIRST_MONSTER_ID - 1]));
        assert!(matches!(started[4], ServerMessage::FighterStates(ref v) if v.len() == 3));
        assert_eq!(started[5], ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS });
        assert!(fight.set_ready(1, true).is_empty());
        assert_eq!(fight.place(1, fight.places[0][1]), None);
    }

    #[test]
    fn the_character_walks_and_pays_mp_for_the_steps() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        let path = compress(&g, 200, &[c1], true).unwrap();
        let out = fight.walk(1, &g, &path);
        assert!(matches!(out[0], ServerMessage::Movement { action: 1, actor: 1, .. }));
        assert_eq!(out[1], game(None, FightAction::Mp { target: 1, delta: -1 }));
        assert_eq!(fight.cell_of(1), c1);
        assert_eq!(fight.fighters[0].mp, 2);
    }

    #[test]
    fn a_walk_is_refused_when_it_costs_more_mp_than_there_is() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, 1, 200);
        fight.fighters[0].mp = 0;
        let path = compress(&g, 200, &[c1], true).unwrap();
        assert_eq!(fight.walk(1, &g, &path), vec![ServerMessage::ActionRefused]);
        assert_eq!(fight.cell_of(1), 200);
    }

    /// The character's walk of one step to the cell `next_to` names, and the foe `foe` on the diagonal `d` of cell 200.
    fn walk_next_to_foe(foe_agility: i64, d: u8) -> (Grid, Fight, MovePath) {
        let (g, mut fight) = started();
        let foe = FIRST_MONSTER_ID;
        set_cell(&mut fight, foe, g.neighbor(200, d, false));
        fight.fighters.iter_mut().find(|f| f.id == foe).unwrap().stats =
            FightStats::default().with(crate::items::effect::AGILITY, foe_agility);
        let path = compress(&g, 200, &[next_to(&g, 200)], true).unwrap();
        (g, fight, path)
    }

    #[test]
    fn a_sure_tackle_cuts_the_walk_and_takes_the_mp_and_the_share_of_ap() {
        // character agility 0 against a foe of 30: the chance is 300 * 25 / 80 - 100 = -7, so every draw tackles
        let (g, mut fight, path) = walk_next_to_foe(30, 3);
        fight.fighters[0].ap = 50;
        let mp = fight.fighters[0].mp;
        let out = fight.walk(1, &g, &path);
        let packet = |kind: i32, text: &str| ServerMessage::GameAction {
            action: None,
            kind,
            fields: vec!["1".to_owned(), text.to_owned()],
        };
        assert_eq!(out, vec![packet(104, ""), packet(129, &format!("1,-{mp}")), packet(102, "1,-3")]);
        assert_eq!(fight.cell_of(1), 200, "the walker does not leave its cell");
        assert_eq!(fight.fighters[0].mp, 0);
        assert_eq!(fight.fighters[0].ap, 47, "50 AP less 50 * -7 / 100 taken without sign");
    }

    #[test]
    fn a_tackle_chance_that_never_draws_lets_the_walk_go_on() {
        // character agility 100 against 0: the chance is 150, above any draw of 0 to 99
        let (g, mut fight, path) = walk_next_to_foe(0, 3);
        fight.fighters[0].stats = FightStats::default().with(crate::items::effect::AGILITY, 100);
        let out = fight.walk(1, &g, &path);
        assert!(matches!(out[0], ServerMessage::Movement { action: 1, actor: 1, .. }), "{out:?}");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. })));
    }

    #[test]
    fn the_tackle_happens_exactly_when_the_seeded_draw_is_above_the_chance() {
        // both agilities 0: the chance is 50, so a draw of 51 to 99 tackles and a draw of 0 to 50 does not
        let (mut tackled, mut passed) = (0, 0);
        for seed in 1..=60u64 {
            let (g, mut fight, path) = walk_next_to_foe(0, 3);
            fight.seed = seed;
            let draw = (roll(seed ^ TACKLE_SALT ^ u64::from(fight.actions), 0) % 100) as i64;
            let out = fight.walk(1, &g, &path);
            let did_tackle = out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. }));
            assert_eq!(did_tackle, draw > 50, "seed {seed}, draw {draw}");
            if did_tackle {
                tackled += 1;
            } else {
                passed += 1;
            }
        }
        assert!(tackled > 0 && passed > 0, "both outcomes must come out of the seeds: {tackled} and {passed}");
    }

    #[test]
    fn a_rooted_walker_is_not_checked_and_draws_nothing() {
        let (g, mut fight, path) = walk_next_to_foe(30, 3);
        fight.fighters[0].states.insert(ROOTED_STATE, 2);
        let before = fight.actions;
        let out = fight.walk(1, &g, &path);
        assert!(matches!(out[0], ServerMessage::Movement { .. }), "{out:?}");
        assert_eq!(fight.actions, before + 1, "the walk is the only action: no tackle packet took a number");
    }

    #[test]
    fn a_rooted_or_carried_foe_is_not_drawn() {
        for state in [ROOTED_STATE, CARRIED_STATE] {
            let (g, mut fight, path) = walk_next_to_foe(30, 3);
            fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().states.insert(state, 2);
            let out = fight.walk(1, &g, &path);
            assert!(matches!(out[0], ServerMessage::Movement { .. }), "state {state}: {out:?}");
        }
    }

    #[test]
    fn a_foe_on_another_diagonal_is_checked_the_same_way() {
        // the foe on diagonal 5 (f) is a neighbour too: the sure tackle cuts the walk as well
        let (g, mut fight, path) = walk_next_to_foe(30, 5);
        let out = fight.walk(1, &g, &path);
        assert!(matches!(out[0], ServerMessage::GameAction { kind: 104, .. }), "{out:?}");
    }

    /// A monster on the neighbour 3 of the character's cell (200), with the agility `walker` and the character's agility
    /// `foe`; returns the grid, the fight, the monster's cell and a free cell next to the monster, away from the character.
    fn monster_next_to_hero(walker: i64, foe: i64) -> (Grid, Fight, i32, i32) {
        let (g, mut fight) = started();
        let from = g.neighbor(200, 3, false);
        set_cell(&mut fight, MONSTER, from);
        let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        monster.stats = FightStats::default().with(crate::items::effect::AGILITY, walker);
        let hero = fight.fighters.iter_mut().find(|f| f.id == 1).unwrap();
        hero.stats = FightStats::default().with(crate::items::effect::AGILITY, foe);
        let away = (0..560)
            .find(|&c| {
                g.walkable(c, true)
                    && g.distance(c, from) == 1
                    && g.distance(c, 200) == 2
                    && fight.fighters.iter().all(|f| f.cell != c)
            })
            .unwrap();
        (g, fight, from, away)
    }

    fn monster_tackle_packet(kind: i32, text: &str) -> ServerMessage {
        ServerMessage::GameAction { action: None, kind, fields: vec![MONSTER.to_string(), text.to_owned()] }
    }

    #[test]
    fn a_monster_walk_away_from_a_foe_meets_the_same_sure_tackle() {
        // monster agility 0 against the character's 30: the chance is -7, so every draw tackles (spec 47 §21)
        let (g, mut fight, from, away) = monster_next_to_hero(0, 30);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ap = 50;
        let mp = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().mp;
        let mut out = Vec::new();
        assert!(!fight.walk_steps(&g, MONSTER, 7, &mut out, vec![away]), "a cut walk is not a move");
        assert_eq!(
            out,
            vec![
                monster_tackle_packet(104, ""),
                monster_tackle_packet(129, &format!("{MONSTER},-{mp}")),
                monster_tackle_packet(102, &format!("{MONSTER},-3"))
            ]
        );
        let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert_eq!((m.cell, m.mp, m.ap), (from, 0, 47), "it does not move, its MP goes to 0, 50 AP less 3");
    }

    #[test]
    fn a_monster_whose_tackle_chance_never_draws_walks_on() {
        // monster agility 100 against 0: the chance is 150, above any draw of 0 to 99
        let (g, mut fight, _from, away) = monster_next_to_hero(100, 0);
        let mut out = Vec::new();
        assert!(fight.walk_steps(&g, MONSTER, 7, &mut out, vec![away]));
        assert!(matches!(out[0], ServerMessage::Movement { action: 7, actor: MONSTER, .. }), "{out:?}");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. })));
    }

    #[test]
    fn a_monster_is_tackled_exactly_when_the_seeded_draw_passes_the_chance() {
        // both agilities 0: the chance is 50, so a draw of 51 to 99 tackles and a draw of 0 to 50 does not
        let (mut tackled, mut passed) = (0, 0);
        for seed in 1..=60u64 {
            let (g, mut fight, _from, away) = monster_next_to_hero(0, 0);
            fight.seed = seed;
            let draw = (roll(seed ^ TACKLE_SALT ^ u64::from(fight.actions), 0) % 100) as i64;
            let mut out = Vec::new();
            let moved = fight.walk_steps(&g, MONSTER, 7, &mut out, vec![away]);
            let did_tackle = out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. }));
            assert_eq!(did_tackle, draw > 50, "seed {seed}, draw {draw}");
            assert_eq!(moved, !did_tackle, "seed {seed}");
            if did_tackle {
                tackled += 1;
            } else {
                passed += 1;
            }
        }
        assert!(tackled > 0 && passed > 0, "both outcomes must come out of the seeds: {tackled} and {passed}");
    }

    #[test]
    fn two_tackle_draws_on_the_same_action_number_are_two_draws() {
        let (_g, mut fight) = started();
        let first = fight.next_tackle_seed();
        let second = fight.next_tackle_seed();
        assert_eq!(first, fight.seed ^ TACKLE_SALT ^ u64::from(fight.actions), "the first draw keeps the §16 seed");
        assert_ne!(first, second, "the second draw of the action takes the next count");
    }

    #[test]
    fn a_rooted_monster_walks_without_any_draw() {
        let (g, mut fight, _from, away) = monster_next_to_hero(0, 30);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.insert(ROOTED_STATE, 2);
        let before = fight.tackle_draws;
        let mut out = Vec::new();
        assert!(fight.walk_steps(&g, MONSTER, 7, &mut out, vec![away]));
        assert!(matches!(out[0], ServerMessage::Movement { action: 7, actor: MONSTER, .. }), "{out:?}");
        assert_eq!(fight.tackle_draws, before, "no draw for a rooted walker");
    }

    #[test]
    fn a_rooted_or_carried_foe_of_a_monster_is_not_drawn() {
        for state in [ROOTED_STATE, CARRIED_STATE] {
            let (g, mut fight, _from, away) = monster_next_to_hero(0, 30);
            fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().states.insert(state, 2);
            let mut out = Vec::new();
            assert!(fight.walk_steps(&g, MONSTER, 7, &mut out, vec![away]), "state {state}: {out:?}");
            assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. })), "state {state}");
        }
    }

    #[test]
    fn a_lapino_cut_once_in_its_turn_does_not_walk_or_draw_again() {
        // the Lapino has no friend: it walks away from its foe, is cut at the first step and has no MP for the rest
        let (g, mut fight, from, _away) = monster_next_to_hero(0, 30);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = LAPINO_IA;
        let before = fight.tackle_draws;
        let out = fight.pass(1, &g, &SpellTable::parse("").unwrap());
        assert_eq!(out.iter().filter(|m| matches!(m, ServerMessage::GameAction { kind: 104, .. })).count(), 1);
        assert_eq!(fight.tackle_draws, before + 1, "one draw in the whole turn");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::Movement { actor: MONSTER, .. })));
        let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert_eq!((m.cell, m.mp), (from, 0));
    }

    #[test]
    fn a_swap_cast_trades_only_with_the_first_target_of_its_area() {
        // spell 445 (effect 8) with a circle of radius 2 around the target cell, foes only (target number 3)
        let table =
            SpellTable::parse("445:1:2:1:5:0:8,0,0,0,100,0d0+0\n").unwrap().with_targets("445:1:C2:3\n").unwrap();
        let known = [Starting { spell: 445, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let (first, second) = (MONSTER, MONSTER - 1);
        let target_cell = next_to(&g, 200);
        set_cell(&mut fight, first, target_cell);
        let second_cell = free_cell_at(&g, &fight, target_cell, 1);
        set_cell(&mut fight, second, second_cell);
        // the first of the two in the fight's order is the one the swap takes
        let swapped = fight.fighters.iter().map(|f| f.id).find(|&id| id == first || id == second).unwrap();
        let untouched = if swapped == first { second } else { first };
        let (swapped_cell, untouched_cell) = (fight.cell_of(swapped), fight.cell_of(untouched));
        let out = fight.cast(1, &g, 445, target_cell, &table, &known);
        let swaps: Vec<_> = out.iter().filter(|m| matches!(m, ServerMessage::GameAction { kind: 4, .. })).collect();
        assert_eq!(
            swaps,
            vec![
                &game(None, FightAction::Displace { kind: 4, actor: 1, target: swapped, cell: CellId(200) }),
                &game(None, FightAction::Displace { kind: 4, actor: 1, target: 1, cell: CellId(swapped_cell as u16) }),
            ],
            "two packets, for the first target only: {out:?}"
        );
        assert_eq!(fight.cell_of(1), swapped_cell, "the caster takes the cell of the first target");
        assert_eq!(fight.cell_of(swapped), 200, "the first target goes to the caster's cell");
        assert_eq!(fight.cell_of(untouched), untouched_cell, "the other foe of the area does not move");
    }

    #[test]
    fn the_swap_trades_the_cells_and_sends_the_two_packets_in_order() {
        let (_g, mut fight) = started();
        let (caster, target) = (FIRST_MONSTER_ID, FIRST_MONSTER_ID - 1);
        set_cell(&mut fight, caster, 250);
        set_cell(&mut fight, target, 265);
        let out = fight.swap(caster, target, SWAP_WITH_ALLY);
        assert_eq!(
            out,
            vec![
                game(None, FightAction::Displace { kind: 4, actor: caster, target, cell: CellId(250) }),
                game(None, FightAction::Displace { kind: 4, actor: caster, target: caster, cell: CellId(265) }),
            ]
        );
        assert_eq!(fight.cell_of(caster), 265);
        assert_eq!(fight.cell_of(target), 250);
    }

    #[test]
    fn the_swap_spells_need_the_right_team_and_the_other_swaps_ignore_it() {
        let (_g, mut fight) = started();
        let (monster, other) = (FIRST_MONSTER_ID, FIRST_MONSTER_ID - 1);
        // the character (team 0) against a monster (team 1)
        assert!(fight.swap(1, monster, SWAP_WITH_ALLY).is_empty(), "438 is not for a foe");
        assert!(fight.swap(monster, other, SWAP_WITH_FOE).is_empty(), "445 is not for an ally");
        assert!(!fight.swap(1, monster, SWAP_WITH_FOE).is_empty(), "445 with a foe");
        assert!(!fight.swap(monster, other, 1000).is_empty(), "other spells do not check the team");
    }

    #[test]
    fn a_rooted_target_refuses_the_three_swap_spells_and_not_the_others() {
        for spell in [SWAP_WITH_ALLY, SWAP_WITH_FOE, SWAP_DETOUR] {
            let (_g, mut fight) = started();
            let (caster, target) =
                if spell == SWAP_WITH_ALLY { (FIRST_MONSTER_ID, FIRST_MONSTER_ID - 1) } else { (1, FIRST_MONSTER_ID) };
            fight.fighters.iter_mut().find(|f| f.id == target).unwrap().states.insert(ROOTED_STATE, 1);
            assert!(fight.swap(caster, target, spell).is_empty(), "spell {spell}");
        }
        let (_g, mut fight) = started();
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().states.insert(ROOTED_STATE, 1);
        assert!(!fight.swap(1, FIRST_MONSTER_ID, 1000).is_empty(), "a rooted target does not stop the other swaps");
    }

    #[test]
    fn a_carrying_or_carried_target_refuses_every_swap() {
        for state in [CARRIER_STATE, CARRIED_STATE] {
            let (_g, mut fight) = started();
            fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().states.insert(state, 1);
            let cell = fight.cell_of(FIRST_MONSTER_ID);
            assert!(fight.swap(1, FIRST_MONSTER_ID, 1000).is_empty(), "state {state}");
            assert_eq!(fight.cell_of(FIRST_MONSTER_ID), cell, "nothing moves");
        }
    }

    #[test]
    fn a_swap_is_refused_by_the_carry_link_of_the_caster_or_of_the_target() {
        // the caster carries the monster; the other monster is free: the caster's link refuses the swap
        let (_g, mut fight) = started();
        link_carry(&mut fight, 1, MONSTER);
        let (old_caster, old_target) = (fight.cell_of(1), fight.cell_of(MONSTER - 1));
        assert!(fight.swap(1, MONSTER - 1, 1000).is_empty(), "the caster carries someone");
        assert_eq!((fight.cell_of(1), fight.cell_of(MONSTER - 1)), (old_caster, old_target));
        // the caster is carried by the monster: the swap is refused by the caster's link
        let (_g, mut fight) = started();
        link_carry(&mut fight, MONSTER, 1);
        assert!(fight.swap(1, MONSTER - 1, 1000).is_empty(), "the caster is carried");
    }

    #[test]
    fn a_carrier_whose_state_a_951_took_still_refuses_the_swap_by_its_link() {
        // the game takes the carrier state only (spec 47 §24, rule 4): the link is still there and refuses the swap
        let (_g, mut fight) = started();
        link_carry(&mut fight, MONSTER, MONSTER - 1);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.remove(&CARRIER_STATE);
        let cell = fight.cell_of(MONSTER);
        assert!(fight.swap(1, MONSTER, 1000).is_empty(), "the link refuses the swap after a 951");
        assert_eq!(fight.cell_of(MONSTER), cell, "nothing moves");
    }

    /// A spell table with the carry (50), the throw (51) and the take of a state (951, state 3) on spells 50, 51 and 52.
    fn carry_table() -> SpellTable {
        SpellTable::parse(
            "50:1:2:1:3:0:50,0,0,0,0,0,0d0+0\n51:1:2:1:3:0:51,0,0,0,0,0,0d0+0\n52:1:2:1:3:0:951,0,0,3,0,0,0d0+0\n",
        )
        .unwrap()
    }

    fn carry_known() -> [Starting; 3] {
        [
            Starting { spell: 50, level: 1, place: 1 },
            Starting { spell: 51, level: 1, place: 2 },
            Starting { spell: 52, level: 1, place: 3 },
        ]
    }

    /// The position of `msg` in `out`, or a panic that prints `out`.
    fn position_in(out: &[ServerMessage], msg: &ServerMessage) -> usize {
        out.iter().position(|m| m == msg).unwrap_or_else(|| panic!("{msg:?} not in {out:?}"))
    }

    fn carry_packets(caster: i64, target: i64, n: u32, on: bool) -> (ServerMessage, ServerMessage) {
        (
            game(Some(n), FightAction::State { caster, target: caster, state: CARRIER_STATE, on }),
            game(Some(n), FightAction::State { caster: target, target, state: CARRIED_STATE, on }),
        )
    }

    #[test]
    fn carry_moves_the_target_to_the_caster_cell_with_both_states_and_sends_three_packets() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        let (caster_on, target_on) = carry_packets(1, MONSTER, 1, true);
        let carry =
            ServerMessage::GameAction { action: Some(1), kind: 50, fields: vec!["1".into(), MONSTER.to_string()] };
        let (a, b, c) = (position_in(&out, &caster_on), position_in(&out, &target_on), position_in(&out, &carry));
        assert!(a < b && b < c, "the order of the carry packets: {out:?}");
        assert_eq!(fight.cell_of(MONSTER), 200, "the target stands on the caster cell");
        assert_eq!(monster_states(&fight).0, vec![(CARRIED_STATE, 1)]);
        assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().states.get(&CARRIER_STATE), Some(&1));
        assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carrying, Some(MONSTER));
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carried_by, Some(1));
    }

    #[test]
    fn carry_with_no_fighter_on_the_cell_sends_nothing() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        let out = fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 50, .. })), "{out:?}");
        assert!(fight.fighters.iter().all(|f| f.carried_by.is_none() && f.carrying.is_none()));
    }

    #[test]
    fn carry_refuses_a_rooted_target_and_sends_nothing() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.insert(ROOTED_STATE, 1);
        let out = fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 50, .. })), "{out:?}");
        assert_eq!(fight.cell_of(MONSTER), c1, "nothing moves");
        assert!(fight.fighters.iter().all(|f| f.carried_by.is_none() && f.carrying.is_none()));
    }

    #[test]
    fn carry_refuses_a_static_summon_and_sends_nothing() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().template = Some(282);
        let out = fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 50, .. })), "{out:?}");
        assert_eq!(fight.cell_of(MONSTER), c1, "nothing moves");
    }

    #[test]
    fn a_carried_fighter_is_off_the_cell_lookups_and_the_carrier_is_found_on_its_cell() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        assert_eq!(fight.fighter_on_cell(200), Some(1), "the carrier is the one on its cell");
        assert!(!fight.fighters.iter().any(|f| f.id == MONSTER && f.carried_by.is_none()));
    }

    #[test]
    fn throw_puts_the_carried_on_a_free_cell_and_sends_the_two_states_off_and_the_throw() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        let free = free_cell_at(&g, &fight, 200, 1);
        let out = fight.cast(1, &g, 51, free, &carry_table(), &carry_known());
        let (caster_off, target_off) = carry_packets(1, MONSTER, 2, false);
        let throw = ServerMessage::GameAction { action: Some(2), kind: 51, fields: vec!["1".into(), free.to_string()] };
        let (a, b, c) = (position_in(&out, &caster_off), position_in(&out, &target_off), position_in(&out, &throw));
        assert!(a < b && b < c, "the order of the throw packets: {out:?}");
        assert_eq!(fight.cell_of(MONSTER), free);
        assert!(fight.fighters.iter().all(|f| f.carried_by.is_none() && f.carrying.is_none()));
        assert!(fight
            .fighters
            .iter()
            .all(|f| !f.states.contains_key(&CARRIER_STATE) && !f.states.contains_key(&CARRIED_STATE)));
    }

    #[test]
    fn throw_on_a_taken_cell_sends_nothing_and_the_carried_stays() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        // a free cell has another fighter put on it: the throw has no cell
        let taken = free_cell_at(&g, &fight, 200, 1);
        set_cell(&mut fight, FIRST_MONSTER_ID - 1, taken);
        let out = fight.cast(1, &g, 51, taken, &carry_table(), &carry_known());
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 51, .. })), "{out:?}");
        assert_eq!(fight.fighter_on_cell(200), Some(1));
        assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carrying, Some(MONSTER));
    }

    #[test]
    fn throw_with_nobody_carried_sends_nothing() {
        let (g, mut fight) = started();
        let free = free_cell_at(&g, &fight, 200, 1);
        let out = fight.cast(1, &g, 51, free, &carry_table(), &carry_known());
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 51, .. })), "{out:?}");
        assert_eq!(fight.cell_of(1), 200);
    }

    #[test]
    fn a_951_on_the_carrier_takes_the_state_off_and_the_link_stays() {
        // the game takes the state only (spec 47 §24, rule 4): the carrier keeps the link to what it carries
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        let take = crate::spells::Effect {
            id: 951,
            min: 0,
            max: 0,
            min_list: Vec::new(),
            max_list: Vec::new(),
            third: 3,
            turns: 0,
            chance: 0,
            dice: None,
        };
        let out = fight.take_state(1, 1, &take, 2);
        assert_eq!(
            out,
            vec![game(Some(2), FightAction::State { caster: 1, target: 1, state: CARRIER_STATE, on: false })]
        );
        assert!(!fight.fighters.iter().find(|f| f.id == 1).unwrap().states.contains_key(&CARRIER_STATE));
        assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carrying, Some(MONSTER));
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carried_by, Some(1));
    }

    /// A damage effect of `damage` (the draw is its minimum when it has no dice).
    fn damage_effect(damage: i64) -> crate::spells::Effect {
        crate::spells::Effect {
            id: 96,
            min: damage,
            max: damage,
            min_list: Vec::new(),
            max_list: Vec::new(),
            third: 0,
            turns: 0,
            chance: 0,
            dice: None,
        }
    }

    fn walk_to(g: &Grid, from: i32, to: i32) -> MovePath {
        compress(g, from, &[to], true).unwrap()
    }

    #[test]
    fn a_carrier_that_walks_takes_the_carried_fighter_to_the_new_cell_without_a_packet_for_it() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        let out = fight.walk(1, &g, &walk_to(&g, 200, c1));
        assert_eq!(fight.cell_of(1), c1);
        assert_eq!(fight.cell_of(MONSTER), c1, "the carried fighter follows");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 950, .. })), "{out:?}");
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carried_by, Some(1));
    }

    #[test]
    fn a_carrier_without_the_carried_state_on_the_other_leaves_it_behind() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.remove(&CARRIED_STATE);
        fight.walk(1, &g, &walk_to(&g, 200, c1));
        assert_eq!(fight.cell_of(1), c1);
        assert_eq!(fight.cell_of(MONSTER), 200, "the game checks both states before it moves the carried one");
    }

    #[test]
    fn a_carried_fighter_that_walks_cuts_the_link_after_the_path_and_the_carrier_packet_comes_first() {
        let (g, mut fight) = started();
        // the monster carries the character, which stands on the monster's cell
        let monster_cell = fight.cell_of(MONSTER);
        assert!(fight.carry(MONSTER, 1, 1).len() == 3);
        // the other monster is far away: a foe next to the walker would tackle it (spec 47 §16)
        let far = free_cell_at(&g, &fight, monster_cell, 4);
        set_cell(&mut fight, FIRST_MONSTER_ID - 1, far);
        let to = next_to(&g, monster_cell);
        let out = fight.walk(1, &g, &walk_to(&g, monster_cell, to));
        assert_eq!(out.len(), 4, "{out:?}");
        assert!(matches!(out[0], ServerMessage::Movement { action: 1, actor: 1, .. }));
        assert_eq!(
            out[1],
            game(None, FightAction::State { caster: MONSTER, target: MONSTER, state: CARRIER_STATE, on: false })
        );
        assert_eq!(out[2], game(None, FightAction::State { caster: 1, target: 1, state: CARRIED_STATE, on: false }));
        assert_eq!(out[3], game(None, FightAction::Mp { target: 1, delta: -1 }));
        assert_eq!(fight.cell_of(1), to);
        assert!(fight.fighters.iter().all(|f| f.carried_by.is_none() && f.carrying.is_none()));
        assert!(fight
            .fighters
            .iter()
            .all(|f| !f.states.contains_key(&CARRIER_STATE) && !f.states.contains_key(&CARRIED_STATE)));
    }

    #[test]
    fn a_carried_fighter_whose_walk_is_refused_keeps_the_link() {
        let (g, mut fight) = started();
        let monster_cell = fight.cell_of(MONSTER);
        fight.carry(MONSTER, 1, 1);
        let far = free_cell_at(&g, &fight, monster_cell, 4);
        set_cell(&mut fight, FIRST_MONSTER_ID - 1, far);
        fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().mp = 0;
        let to = next_to(&g, monster_cell);
        let out = fight.walk(1, &g, &walk_to(&g, monster_cell, to));
        assert_eq!(out, vec![ServerMessage::ActionRefused]);
        assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carried_by, Some(MONSTER));
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carrying, Some(1));
    }

    #[test]
    fn a_carried_monster_that_walks_on_its_turn_cuts_the_link_before_its_mp_packet() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        // the monster is now on the character's cell and carried; its own walk cuts the link
        let mut out = Vec::new();
        assert!(fight.walk_steps(&g, MONSTER, 3, &mut out, vec![c1]));
        let (caster_off, target_off) = carry_packets(1, MONSTER, 3, false);
        let caster_off = match caster_off {
            ServerMessage::GameAction { kind, fields, .. } => ServerMessage::GameAction { action: None, kind, fields },
            m => m,
        };
        let target_off = match target_off {
            ServerMessage::GameAction { kind, fields, .. } => ServerMessage::GameAction { action: None, kind, fields },
            m => m,
        };
        assert!(position_in(&out, &caster_off) < position_in(&out, &target_off), "{out:?}");
        assert!(matches!(out.last(), Some(ServerMessage::GameAction { kind: 129, .. })), "the MP comes last: {out:?}");
        assert_eq!(fight.cell_of(MONSTER), c1);
    }

    #[test]
    fn a_carrier_that_dies_by_damage_frees_the_carried_one_on_its_cell_with_the_carried_packet_first() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        set_life(&mut fight, 1, 10);
        let out = fight.apply_effect(&g, FIRST_MONSTER_ID - 1, 1, 200, &damage_effect(50), 1, 0, 4);
        let (caster_off, target_off) = carry_packets(1, MONSTER, 4, false);
        assert!(position_in(&out, &target_off) < position_in(&out, &caster_off), "{out:?}");
        assert_eq!(
            fight.fighter_on_cell(200),
            Some(MONSTER),
            "the freed fighter stands on the cell where its carrier fell"
        );
        assert!(fight.fighters.iter().all(|f| f.carried_by.is_none() && f.carrying.is_none()));
    }

    #[test]
    fn a_carrier_that_lost_its_carrier_state_frees_nobody_when_it_dies() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().states.remove(&CARRIER_STATE);
        set_life(&mut fight, 1, 10);
        let out = fight.apply_effect(&g, FIRST_MONSTER_ID - 1, 1, 200, &damage_effect(50), 1, 0, 4);
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 950, .. })), "{out:?}");
        assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carrying, Some(MONSTER));
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carried_by, Some(1));
    }

    #[test]
    fn a_carried_fighter_that_dies_frees_nothing_as_the_game_does() {
        // spec 47 §25, rule 4: the link stays with the dead fighter; the game sends nothing for it
        let (g, mut fight) = started();
        let monster_cell = fight.cell_of(MONSTER);
        fight.carry(MONSTER, 1, 1);
        set_life(&mut fight, 1, 10);
        let out = fight.apply_effect(&g, FIRST_MONSTER_ID - 1, 1, monster_cell, &damage_effect(50), 1, 0, 2);
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 950, .. })), "{out:?}");
        assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().carried_by, Some(MONSTER));
    }

    #[test]
    fn teleport_is_refused_for_a_carrier_and_for_a_carried_fighter_and_works_for_a_free_one() {
        let (g, mut fight) = started();
        let free = free_cell_at(&g, &fight, 200, 1);
        let control = fight.teleport(&g, 1, free, 1);
        assert!(!control.is_empty(), "a free fighter teleports");
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 50, c1, &carry_table(), &carry_known());
        let free = free_cell_at(&g, &fight, 200, 1);
        assert!(fight.teleport(&g, 1, free, 2).is_empty(), "a carrier does not teleport");
        assert_eq!(fight.cell_of(1), 200);
        // the carried one: the monster carries the character
        let (g, mut fight) = started();
        let monster_cell = fight.cell_of(MONSTER);
        fight.carry(MONSTER, 1, 1);
        let free = free_cell_at(&g, &fight, monster_cell, 1);
        assert!(fight.teleport(&g, 1, free, 2).is_empty(), "a carried fighter does not teleport");
        assert_eq!(fight.cell_of(1), monster_cell);
    }

    /// The melee spell 7 of [`started_with_a_melee_spell`] with a failure rate of `failure` and a critical rate of
    /// `critical` (1 always fires); its critical effect is 10 of damage against the normal 4.
    fn monster_table(failure: u32, critical: u32) -> SpellTable {
        SpellTable::parse("7:1:3:1:1:0:100,4,4\n")
            .unwrap()
            .with_types("7:0\n")
            .unwrap()
            .with_criticals(&format!("7:1:{critical}:{failure}:0:0:-:-:100,10,10\n"))
            .unwrap()
    }

    #[test]
    fn a_monster_failure_sends_302_and_applies_nothing() {
        let (g, mut fight, _) = started_with_a_melee_spell();
        let c3 = g.neighbor(200, 3, true);
        set_cell(&mut fight, MONSTER, c3);
        fight.fighters[0].mp = 0;
        fight.fighters[0].ap = 1;
        let out = fight.pass(1, &g, &monster_table(1, 0));
        assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 302, .. })), "GA;302");
        assert_eq!(life_of(&fight, 1), 50, "the failure hits nobody");
        assert!(fight.launches(MONSTER, 7).is_empty(), "no launch record");
    }

    #[test]
    fn a_monster_critical_sends_300_and_301_and_hits_with_the_critical_damage() {
        let (g, mut fight, _) = started_with_a_melee_spell();
        let c3 = g.neighbor(200, 3, true);
        set_cell(&mut fight, MONSTER, c3);
        fight.fighters[0].mp = 0;
        fight.fighters[0].ap = 1;
        let out = fight.pass(1, &g, &monster_table(0, 1));
        assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. })), "GA;301");
        assert_eq!(life_of(&fight, 1), 40, "the critical damage of 10");
    }

    #[test]
    fn a_monster_next_to_the_character_hits_it_and_the_turn_comes_back_restored() {
        let (g, mut fight, table) = started_with_a_melee_spell();
        let c3 = g.neighbor(200, 3, true);
        set_cell(&mut fight, MONSTER, c3);
        fight.fighters[0].mp = 0;
        fight.fighters[0].ap = 1;
        let out = fight.pass(1, &g, &table);
        assert_eq!(out[0], ServerMessage::TurnFinished(1));
        assert!(out.contains(&game(Some(1), FightAction::Life { source: MONSTER, target: 1, delta: -4 })));
        assert_eq!(life_of(&fight, 1), 46);
        assert_eq!(fight.fighters[0].ap, 6, "AP is back at the start of the turn");
        assert_eq!(fight.fighters[0].mp, 3, "MP is back at the start of the turn");
        assert_eq!(out.last(), Some(&ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS }));
    }

    #[test]
    fn a_far_monster_walks_towards_the_character_with_its_mp() {
        let (g, mut fight) = started();
        let before = fight.cell_of(MONSTER);
        let gap = g.distance(before, 200);
        let out = fight.pass(1, &g, &SpellTable::parse("").unwrap());
        let after = fight.cell_of(MONSTER);
        assert!(after != before, "the monster stayed still");
        assert!(g.distance(after, 200) < gap);
        assert!(out.iter().any(|m| matches!(m, ServerMessage::Movement { actor: MONSTER, .. })));
    }

    /// A spell (id 30, level 1) that costs 2 AP and reaches cells 1 to 2 away.
    fn reach_table() -> SpellTable {
        SpellTable::parse("30:1:2:1:2:0:118,5,5,3,100,0d0+0\n").unwrap()
    }

    /// The first free walkable cell at distance `d` from `to`, not on a living fighter.
    fn free_cell_at(g: &Grid, fight: &Fight, to: i32, d: i32) -> i32 {
        let taken: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).collect();
        (0..560).find(|&c| g.walkable(c, true) && !taken.contains(&c) && g.distance(c, to) == d).unwrap()
    }

    fn set_mp_ap(fight: &mut Fight, id: i64, mp: i64, ap: i64) {
        let f = fight.fighters.iter_mut().find(|f| f.id == id).unwrap();
        f.mp = mp;
        f.ap = ap;
    }

    #[test]
    fn a_monster_walks_until_its_spell_reaches_its_ally_and_stops_there() {
        let (g, mut fight) = started();
        let ally = MONSTER - 1;
        let goal = fight.cell_of(ally);
        let far = free_cell_at(&g, &fight, goal, 5);
        set_cell(&mut fight, MONSTER, far);
        set_mp_ap(&mut fight, MONSTER, 5, 6);
        let mut out = Vec::new();
        assert!(fight.move_to_cast(&g, reach_table().level(30, 1).unwrap(), MONSTER, ally, 1, &mut out));
        assert_eq!(g.distance(fight.cell_of(MONSTER), goal), 2, "stops on the first cell where the spell reaches");
        assert!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().mp < 5, "the walk spent no MP");
        assert!(out.iter().any(|m| matches!(m, ServerMessage::Movement { actor: MONSTER, .. })));
    }

    #[test]
    fn a_monster_already_in_reach_or_without_ap_does_not_walk() {
        let (g, mut fight) = started();
        let ally = MONSTER - 1;
        let goal = fight.cell_of(ally);
        let near = free_cell_at(&g, &fight, goal, 2);
        set_cell(&mut fight, MONSTER, near);
        set_mp_ap(&mut fight, MONSTER, 5, 6);
        let mut out = Vec::new();
        assert!(!fight.move_to_cast(&g, reach_table().level(30, 1).unwrap(), MONSTER, ally, 1, &mut out));
        assert_eq!(fight.cell_of(MONSTER), near);
        let far = free_cell_at(&g, &fight, goal, 5);
        set_cell(&mut fight, MONSTER, far);
        set_mp_ap(&mut fight, MONSTER, 5, 1);
        assert!(!fight.move_to_cast(&g, reach_table().level(30, 1).unwrap(), MONSTER, ally, 1, &mut out));
        assert_eq!(fight.cell_of(MONSTER), far);
        assert!(out.is_empty());
    }

    #[test]
    fn with_one_mp_a_monster_takes_one_step_towards_its_ally() {
        let (g, mut fight) = started();
        let ally = MONSTER - 1;
        let goal = fight.cell_of(ally);
        let far = free_cell_at(&g, &fight, goal, 5);
        set_cell(&mut fight, MONSTER, far);
        set_mp_ap(&mut fight, MONSTER, 1, 6);
        let mut out = Vec::new();
        assert!(fight.move_to_cast(&g, reach_table().level(30, 1).unwrap(), MONSTER, ally, 1, &mut out));
        assert_eq!(g.distance(fight.cell_of(MONSTER), goal), 4);
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().mp, 0);
    }

    /// The Lapino's spells: 40 is a buff of 3 turns, 41 a heal of 10, both cost 2 AP and reach cells 1 to 2 away.
    fn lapino_table() -> SpellTable {
        SpellTable::parse("40:1:2:1:2:0:118,5,5,3,100,0d0+0\n41:1:2:1:2:0:108,10,10,0,100,0d0+0\n")
            .unwrap()
            .with_types("40:1\n41:3\n")
            .unwrap()
    }

    /// Makes the first monster a Lapino with its two spells.
    fn make_lapino(fight: &mut Fight) {
        let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        f.ia = LAPINO_IA;
        f.spells = vec![(40, 1), (41, 1)];
    }

    #[test]
    fn the_influence_of_a_buff_follows_the_game_table_and_the_middle_jet() {
        // spec 44 §38: 96 gives 100 times the middle of its jet, taken away for the caster's own team
        let dice = |text: &str| spells::Effect { dice: spells::Dice::parse(text), ..spells::Effect::new(96, 1, 1) };
        assert_eq!(middle_jet(&dice("2d6+1")), 7, "(1 + 6) / 2 * 2 + 1");
        assert_eq!(middle_jet(&dice("0d0+1")), 1);
        assert_eq!(middle_jet(&spells::Effect::new(96, 1, 1)), 0, "no jet reads as 0");
        assert_eq!(buff_influence(&[dice("0d0+1")], false), 100);
        assert_eq!(buff_influence(&[dice("0d0+1")], true), -100);
        let fixed = spells::Effect::new(265, 1, 1);
        assert_eq!(buff_influence(&[fixed], false), -1000, "265 falls through to 765");
        assert_eq!(buff_influence(&[spells::Effect::new(132, 1, 1)], false), 2000);
    }

    #[test]
    fn get_influence_follows_the_game_damage_table_by_jet() {
        // spec 44 §48: 91 to 100 give 500 times the middle, 101 gives 1000 times the maximum, 168 gives 1500 times the
        // maximum, 950 is fixed at 2500, anything else is the middle of its jet
        let jet =
            |id: u32, text: &str| spells::Effect { dice: spells::Dice::parse(text), ..spells::Effect::new(id, 1, 1) };
        assert_eq!(max_jet(&jet(101, "2d6+1")), 13, "2 * 6 + 1");
        assert_eq!(middle_jet(&jet(101, "2d6+1")), 7);
        assert_eq!(get_influence(&[jet(95, "2d6+1")]), 500 * 7, "91 to 100: 500 times the middle");
        assert_eq!(get_influence(&[jet(101, "2d6+1")]), 1000 * 13, "101: 1000 times the maximum");
        assert_eq!(get_influence(&[jet(168, "2d6+1")]), 1500 * 13, "168: 1500 times the maximum");
        assert_eq!(get_influence(&[spells::Effect::new(950, 1, 1)]), 2500, "950 is fixed");
        assert_eq!(get_influence(&[jet(132, "2d6+1")]), 7, "any other id: the middle of the jet");
        assert_eq!(get_influence(&[spells::Effect::new(132, 1, 1)]), 0, "no jet reads as 0");
        assert_eq!(get_influence(&[jet(101, "2d6+1"), jet(132, "2d6+1")]), 1000 * 13 + 7, "the effects add up");
    }

    #[test]
    fn the_lapino_buffs_its_ally_with_the_best_influence_not_the_first_buff() {
        // spec 44 §38: 40 (effect 132, -2000 to an ally) comes first, 41 (effect 96 with jet 0d0+1, -100) is the best
        let table = SpellTable::parse("40:1:2:1:2:0:132,1,1,0,100,0d0+0\n41:1:2:1:2:0:96,1,1,0,100,0d0+1\n")
            .unwrap()
            .with_types("40:1\n41:1\n")
            .unwrap();
        let (_, mut fight) = started();
        let ally = FIRST_MONSTER_ID - 1;
        set_cell(&mut fight, ally, cells().into_iter().find(|&c| c != 200).unwrap());
        let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        f.ia = LAPINO_IA;
        f.spells = vec![(40, 1), (41, 1)];
        f.ap = 6;
        assert_eq!(fight.lapino_buff(&table, MONSTER, ally), Some((41, 1)));
    }

    #[test]
    fn the_lapino_does_not_fall_back_to_a_cheaper_buff_when_the_best_one_does_not_fit() {
        // spec 44 §65: 40 (effect 96, -100 to an ally of its team) is the best but costs 6 AP; 41 (effect 132) costs 2
        // and would fit. The game chooses 40 and then casts nothing this step.
        let table = SpellTable::parse("40:1:6:1:2:0:96,1,1,0,100,0d0+1\n41:1:2:1:2:0:132,1,1,0,100,0d0+0\n")
            .unwrap()
            .with_types("40:1\n41:1\n")
            .unwrap();
        let (g, mut fight) = started();
        let ally = MONSTER - 1;
        let beside = next_to(&g, fight.cell_of(MONSTER));
        set_cell(&mut fight, ally, beside);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = LAPINO_IA;
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells = vec![(40, 1), (41, 1)];
        set_mp_ap(&mut fight, MONSTER, 3, 3);
        assert_eq!(fight.lapino_buff(&table, MONSTER, ally), Some((40, 1)));
        fight.pass(1, &g, &table);
        let a = fight.fighters.iter().find(|f| f.id == ally).unwrap();
        assert!(a.buffs.is_empty(), "the Lapino cast the cheaper buff instead of waiting");
    }

    #[test]
    fn the_lapino_chooses_the_best_buff_even_when_the_ally_already_carries_it() {
        // spec 44 §65: the game does not check a buff the ally carries, so the choice is the same
        let table = SpellTable::parse("40:1:2:1:2:0:96,1,1,0,100,0d0+1\n41:1:2:1:2:0:132,1,1,0,100,0d0+0\n")
            .unwrap()
            .with_types("40:1\n41:1\n")
            .unwrap();
        let (_, mut fight) = started();
        let ally = MONSTER - 1;
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells = vec![(40, 1), (41, 1)];
        fight.add_buff(ally, MONSTER, 96, 1, 5, 40);
        assert_eq!(fight.lapino_buff(&table, MONSTER, ally), Some((40, 1)));
    }

    #[test]
    fn the_lapino_takes_its_buff_and_its_heal_by_type() {
        // spec 44 §34: the ally buff is a spell of type 1 and the heal one of type 3, whatever their effects
        let (g, mut fight) = started();
        make_lapino(&mut fight);
        let friend = FIRST_MONSTER_ID - 1;
        let beside = next_to(&g, fight.cell_of(MONSTER));
        set_cell(&mut fight, friend, beside);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ap = 6;
        let by = |types: &str| {
            SpellTable::parse("40:1:2:1:2:0:118,5,5,3,100,0d0+0\n41:1:2:1:2:0:108,10,10,0,100,0d0+0\n")
                .unwrap()
                .with_types(types)
                .unwrap()
        };
        assert!(fight.lapino_buff(&by("40:2\n41:3\n"), MONSTER, friend).is_none(), "a type 2 spell is no ally buff");
        assert_eq!(fight.lapino_buff(&by("40:1\n41:3\n"), MONSTER, friend), Some((40, 1)));
        let me = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        let cell = fight.cell_of(friend);
        assert_eq!(fight.best_heal(&g, &by("40:1\n41:3\n"), me, cell), Some((41, 1)));
        assert_eq!(fight.best_heal(&g, &by("40:1\n41:4\n"), me, cell), None, "a teleport of type 4 is no heal");
    }

    #[test]
    fn a_lapino_buffs_its_hurt_ally_and_then_heals_it_in_the_same_turn() {
        let (g, mut fight) = started();
        make_lapino(&mut fight);
        let ally = MONSTER - 1;
        let near = next_to(&g, fight.cell_of(ally));
        set_cell(&mut fight, MONSTER, near);
        set_mp_ap(&mut fight, MONSTER, 3, 6);
        set_life(&mut fight, ally, 20);
        fight.pass(1, &g, &lapino_table());
        let a = fight.fighters.iter().find(|f| f.id == ally).unwrap();
        assert!(a.buffs.iter().any(|b| b.spell == 40), "the ally got no buff");
        assert!(a.life > 20, "the hurt ally was not healed");
        assert!(a.life <= a.max_life, "the heal went over the maximum life");
    }

    #[test]
    fn a_lapino_without_a_friend_walks_away_from_its_foes() {
        let (g, mut fight) = started();
        make_lapino(&mut fight);
        set_life(&mut fight, MONSTER - 1, 0);
        let hero_cell = fight.cell_of(1);
        let near = next_to(&g, hero_cell);
        set_cell(&mut fight, MONSTER, near);
        set_mp_ap(&mut fight, MONSTER, 3, 6);
        // agility 100 against the character's 0: the tackle chance is 150 and never draws (spec 47 §21), so this test
        // is about the walk and not about the tackle of the Lapino's first step
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().stats =
            FightStats::default().with(crate::items::effect::AGILITY, 100);
        fight.pass(1, &g, &lapino_table());
        let after = fight.cell_of(MONSTER);
        assert!(after != near, "the Lapino stayed next to the character");
        assert!(g.distance(after, hero_cell) > g.distance(near, hero_cell));
    }

    /// The Lapino's buff that needs sight (spec 44 R10, 2): with a fighter between the Lapino and its ally, and no MP to
    /// walk, it casts nothing; with the sight clear, it casts the buff on the ally.
    #[test]
    fn the_lapino_buff_that_needs_sight_is_not_cast_through_a_fighter() {
        let table = SpellTable::parse("40:1:2:1:3:1:118,5,5,3,100,0d0+0\n").unwrap().with_types("40:1\n").unwrap();
        for blocked in [true, false] {
            let (g, mut fight) = open_sight();
            make_lapino(&mut fight);
            let ally = MONSTER - 1;
            let lapino = fight.cell_of(MONSTER);
            let middle = along(&g, lapino, 1, 1);
            set_cell(&mut fight, ally, along(&g, lapino, 1, 2));
            set_cell(&mut fight, 1, if blocked { middle } else { along(&g, lapino, 5, 3) });
            set_mp_ap(&mut fight, MONSTER, 0, 6);
            fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells = vec![(40, 1)];
            let mut out = Vec::new();
            fight.lapino_turn(&g, &table, MONSTER, 1, &mut out);
            let a = fight.fighters.iter().find(|f| f.id == ally).unwrap();
            assert_eq!(a.buffs.is_empty(), blocked, "sight through a fighter: blocked is {blocked}");
        }
    }

    /// A hidden fighter (the invisibility buff, effect 150) is no candidate of the monsters' searches for the nearest foe or
    /// ally, of the lowest-life foes, nor of IA 1's list (spec 44 R10, 3). The Lapino's own ally search keeps it, as
    /// the game's does.
    #[test]
    fn a_hidden_fighter_is_no_candidate_of_the_ai_searches_but_the_lapino_friend_search_keeps_it() {
        let hidden = |id: i64, fight: &mut Fight| {
            let buff = Buff {
                effect: INVISIBILITY_EFFECT,
                value: 0,
                turns: 2,
                caster: id,
                spell: 0,
                debuffable: true,
                over_time: None,
                on_hit: None,
                state: None,
            };
            fight.fighters.iter_mut().find(|f| f.id == id).unwrap().buffs.push(buff);
        };
        let (g, mut fight) = started();
        let ally = MONSTER - 1;
        assert_eq!(fight.nearest_friend(&g, MONSTER), Some(ally));
        assert_eq!(fight.nearest_foe(&g, MONSTER), Some(1));
        assert!(fight.ia1_ranked(&g, MONSTER, true).contains(&ally));
        hidden(ally, &mut fight);
        hidden(1, &mut fight);
        assert_eq!(fight.nearest_friend(&g, MONSTER), None, "the hidden ally is not the nearest friend");
        assert_eq!(fight.nearest_foe(&g, MONSTER), None, "the hidden character is no foe to walk to");
        assert!(fight.foes_low_life_first(MONSTER).is_empty());
        assert!(!fight.ia1_ranked(&g, MONSTER, true).contains(&ally));
        assert!(!fight.ia1_ranked(&g, MONSTER, false).contains(&1));
        assert_eq!(
            fight.nearest_friend_no_summon(&g, MONSTER),
            Some(ally),
            "the Lapino's search does not look at hidden"
        );
    }

    /// The Lapino takes the first of two buffs of equal influence in the game's walk of the spell map, which goes by
    /// the spell id: 40 before 42, whatever the order of the monster's list (spec 44 R10, 5a).
    #[test]
    fn the_lapino_takes_the_first_of_equal_buffs_in_the_game_order_of_the_spell_ids() {
        let table = SpellTable::parse("40:1:2:1:2:0:118,5,5,3,100,0d0+0\n42:1:2:1:2:0:118,5,5,3,100,0d0+0\n")
            .unwrap()
            .with_types("40:1\n42:1\n")
            .unwrap();
        let (_, mut fight) = started();
        let ally = FIRST_MONSTER_ID - 1;
        set_cell(&mut fight, ally, cells().into_iter().find(|&c| c != 200).unwrap());
        let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        f.ia = LAPINO_IA;
        f.spells = vec![(42, 1), (40, 1)];
        f.ap = 6;
        assert_eq!(fight.lapino_buff(&table, MONSTER, ally), Some((40, 1)));
    }

    /// On a tie the nearest ally is the first one of the game's walk, which lists the monsters' team and orders each
    /// team by the id hash: of -2001 and -2002 at the same distance, -2001 (spec 44 R10, 5b). The list order of our
    /// fight does not change it.
    #[test]
    fn the_nearest_ally_on_a_tie_is_the_first_one_of_the_game_walk() {
        let (g, mut fight) = started();
        let mut third = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().clone();
        third.id = FIRST_MONSTER_ID - 2;
        fight.fighters.push(third);
        let lapino = fight.cell_of(MONSTER);
        let free: Vec<i32> = (0..8u8)
            .map(|d| g.neighbor(lapino, d, true))
            .filter(|&c| c >= 0 && fight.fighters.iter().all(|f| f.cell != c))
            .take(2)
            .collect();
        assert_eq!(free.len(), 2, "two free cells next to the Lapino");
        set_cell(&mut fight, FIRST_MONSTER_ID - 1, free[0]);
        set_cell(&mut fight, FIRST_MONSTER_ID - 2, free[1]);
        assert_eq!(fight.nearest_friend_no_summon(&g, MONSTER), Some(FIRST_MONSTER_ID - 1));
        assert_eq!(fight.nearest_friend(&g, MONSTER), Some(FIRST_MONSTER_ID - 1));
        let last = fight.fighters.len() - 1;
        let other = fight.fighters.iter().position(|f| f.id == FIRST_MONSTER_ID - 1).unwrap();
        fight.fighters.swap(other, last);
        assert_eq!(fight.nearest_friend(&g, MONSTER), Some(FIRST_MONSTER_ID - 1), "the list order is not the game's");
    }

    /// The cell `steps` cells away from `from` in the diagonal direction `d` (the test grid has no walls).
    fn along(g: &Grid, from: i32, d: u8, steps: u32) -> i32 {
        (0..steps).fold(from, |c, _| g.neighbor(c, d, true))
    }

    /// The table of a spell 7 (AP 3) with the range `min..max`, the line of sight flag and the launch fields.
    fn launch_table(range: (i32, i32), sight: u8, launch: &str) -> SpellTable {
        let base = format!("7:1:3:{}:{}:{sight}:-\n", range.0, range.1);
        // `launch` is line:per_turn:per_target:cooldown:modifiable_range
        let f: Vec<&str> = launch.split(':').collect();
        let targets = format!("7:1:-:-:{}:0:{}:{}:{}:{}\n", f[0], f[1], f[2], f[3], f[4]);
        SpellTable::parse(&base).unwrap().with_targets(&targets).unwrap()
    }

    /// The test fight with the sight of every cell open (the test grid blocks it).
    fn open_sight() -> (Grid, Fight) {
        let (mut g, fight) = started();
        for c in &mut g.cells {
            c.free_sight = true;
        }
        (g, fight)
    }

    fn cast_7(fight: &mut Fight, g: &Grid, table: &SpellTable, cell: i32) -> Vec<ServerMessage> {
        fight.cast(1, g, 7, cell, table, &[Starting { spell: 7, level: 1, place: 1 }])
    }

    /// A damage spell (7, level 1, 4 life, range 1 to 3, no sight) with the failure of `rate` (1 always fails) and the
    /// flag that ends the turn; its criticals are not given.
    fn failing_table(rate: u32, ends_turn: u8) -> SpellTable {
        SpellTable::parse("7:1:3:1:3:0:100,4,4\n")
            .unwrap()
            .with_criticals(&format!("7:1:0:{rate}:{ends_turn}:0:-:-:-\n"))
            .unwrap()
    }

    /// The damage spell 7 with a critical rate of 1 (a character's rate is then 2: half of the casts), its critical
    /// effect 100 of 10 against 4 for the normal one, and a sprite and infos on its level.
    fn critical_table(sprite: i32, infos: &str) -> SpellTable {
        SpellTable::parse("7:1:3:1:3:0:100,4,4\n")
            .unwrap()
            .with_criticals(&format!("7:1:1:0:0:{sprite}:{infos}:-:100,10,10\n"))
            .unwrap()
    }

    #[test]
    fn a_critical_cast_sends_300_then_301_and_applies_the_critical_effects() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, c1);
        let table = critical_table(0, "-");
        let (mut criticals, mut normals) = (0, 0);
        for _ in 0..40 {
            fight.fighters[0].ap = 6;
            set_life(&mut fight, MONSTER, 50);
            let out = cast_7(&mut fight, &g, &table, c1);
            let critical = out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. }));
            let lost = 50 - life_of(&fight, MONSTER);
            assert_eq!(lost, if critical { 10 } else { 4 }, "the critical effect replaces the normal one");
            if critical {
                criticals += 1;
                assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300, .. })), "GA;300 first");
            } else {
                normals += 1;
            }
        }
        assert!(criticals > 0 && normals > 0, "{criticals} criticals and {normals} normal casts of 40");
    }

    #[test]
    fn a_cast_sends_the_sprite_and_the_infos_of_its_level() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].ap = 6;
        let out = cast_7(&mut fight, &g, &critical_table(77, "two words"), c1);
        let text = format!("7,{c1},77,1,two words");
        assert!(out
            .iter()
            .any(|m| matches!(m, ServerMessage::GameAction { kind: 300, fields, .. } if fields[1] == text)));
    }

    #[test]
    fn the_caster_critical_bonus_lowers_the_rate_and_raises_the_criticals() {
        let count = |bonus: i64| {
            let (g, mut fight) = started();
            let c1 = next_to(&g, fight.cell_of(1));
            set_cell(&mut fight, MONSTER, c1);
            if bonus != 0 {
                fight.add_buff(1, 1, crate::items::effect::CRITICAL, bonus, 5, 900);
            }
            let table = SpellTable::parse("7:1:3:1:3:0:100,4,4\n")
                .unwrap()
                .with_criticals("7:1:10:0:0:0:-:-:100,10,10\n")
                .unwrap();
            let mut criticals = 0;
            for _ in 0..200 {
                fight.fighters[0].ap = 6;
                set_life(&mut fight, MONSTER, 50_000);
                let out = cast_7(&mut fight, &g, &table, c1);
                criticals += out.iter().filter(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. })).count();
            }
            criticals
        };
        // the rate is 10 without the bonus (12 after the agility divisor), 2 with 8 of bonus (half of the casts)
        let (plain, bonus) = (count(0), count(8));
        assert!(bonus > plain + 50, "{bonus} criticals with the bonus, {plain} without, of 200 each");
    }

    #[test]
    fn without_a_critical_rate_no_cast_is_critical() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, c1);
        for _ in 0..20 {
            fight.fighters[0].ap = 6;
            let out = cast_7(&mut fight, &g, &launch_table((1, 3), 0, "0:0:0:0:0"), c1);
            assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. })));
        }
    }

    #[test]
    fn a_refused_cast_with_a_message_ends_with_the_zero_ap_line_on_the_wire() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        fight.fighters[0].ap = 2;
        let out = cast_7(&mut fight, &g, &launch_table((1, 3), 0, "0:0:0:0:0"), c1);
        let wire: Vec<String> = out.iter().map(|m| m.write()).collect();
        assert_eq!(wire, vec!["Im1170;2~3".to_string(), "GA;102;1;1,-0".to_string()]);
    }

    #[test]
    fn a_failure_draw_is_one_in_the_rate_and_never_with_a_rate_of_zero() {
        assert!(!one_in(7, 0));
        assert!(one_in(7, 1), "a rate of 1 always fails");
        let hits = (0..4000u64).filter(|&s| one_in(s.wrapping_mul(0x2545_F491), 4)).count();
        assert!((800..1200).contains(&hits), "{hits} of 4000 with a rate of 4");
    }

    #[test]
    fn a_failed_cast_sends_302_spends_the_ap_and_applies_nothing() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].ap = 6;
        let out = cast_7(&mut fight, &g, &failing_table(1, 0), c1);
        assert!(out.contains(&game(Some(1), FightAction::SpellFailed { caster: 1, spell: 7 })));
        assert!(out.contains(&game(Some(1), FightAction::Ap { target: 1, delta: -3 })));
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300 | 301 | 100, .. })));
        assert_eq!(life_of(&fight, MONSTER), 50, "no damage");
        assert_eq!(fight.fighters[0].ap, 3, "the AP are spent");
        assert!(fight.launches(1, 7).is_empty(), "a failure writes no launch record");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(_))), "the turn goes on");
    }

    #[test]
    fn a_failure_that_ends_the_turn_passes_it_after_the_ap_message() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].ap = 6;
        let out = cast_7(&mut fight, &g, &failing_table(1, 1), c1);
        let failed = out.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: 302, .. })).unwrap();
        let finished = out.iter().position(|m| *m == ServerMessage::TurnFinished(1)).unwrap();
        assert!(failed < finished, "the failure comes before the end of the turn");
        assert_eq!(life_of(&fight, MONSTER), 50);
    }

    #[test]
    fn a_failure_rate_of_zero_never_fails_and_the_cast_applies() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].ap = 6;
        let out = cast_7(&mut fight, &g, &failing_table(0, 1), c1);
        assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300, .. })));
        assert!(life_of(&fight, MONSTER) < 50, "the damage applies");
        assert_eq!(fight.launches(1, 7).len(), 1, "a cast writes its launch record");
    }

    #[test]
    fn a_cast_short_of_ap_is_refused_with_the_ap_left_and_the_cost() {
        let (g, mut fight) = started();
        let table = launch_table((1, 3), 0, "0:0:0:0:0");
        let c1 = next_to(&g, fight.cell_of(1));
        fight.fighters[0].ap = 2;
        assert_eq!(
            cast_7(&mut fight, &g, &table, c1),
            vec![ServerMessage::Info { code: "1170".into(), params: Some("2~3".into()) }, zero_ap(1)]
        );
    }

    #[test]
    fn a_cell_off_the_map_is_refused_with_its_message() {
        let (g, mut fight) = started();
        let table = launch_table((1, 3), 0, "0:0:0:0:0");
        assert_eq!(
            cast_7(&mut fight, &g, &table, 100_000),
            vec![ServerMessage::Info { code: "1172".into(), params: None }, zero_ap(1)]
        );
    }

    #[test]
    fn a_line_spell_needs_a_diagonal_and_is_refused_with_1173_off_it() {
        let (g, mut fight) = started();
        let table = launch_table((1, 3), 0, "1:0:0:0:0");
        let me = fight.cell_of(1);
        let off = g.neighbor(g.neighbor(me, 1, true), 3, true);
        assert!(sight::straight_direction(&g, me, off).is_none(), "the test cell must be off the diagonals");
        assert_eq!(
            cast_7(&mut fight, &g, &table, off),
            vec![ServerMessage::Info { code: "1173".into(), params: None }, zero_ap(1)]
        );
        let on = along(&g, me, 1, 2);
        assert!(!cast_7(&mut fight, &g, &table, on).contains(&ServerMessage::ActionRefused));
    }

    #[test]
    fn spell_67_needs_the_sight_from_the_neighbour_cell_and_is_refused_with_1174() {
        let (g, mut fight) = started();
        let mut g = g;
        let me = fight.cell_of(1);
        let target = along(&g, me, 1, 3);
        // the sight from the neighbour (one cell away) to the target passes the cell two away: it blocks
        let blocked = along(&g, me, 1, 2);
        g.cells[blocked as usize].free_sight = false;
        let table_67 = SpellTable::parse("67:1:3:1:3:0:-\n").unwrap();
        let cast_67 = |fight: &mut Fight, g: &Grid| {
            fight.cast(1, g, 67, target, &table_67, &[Starting { spell: 67, level: 1, place: 1 }])
        };
        assert_eq!(
            cast_67(&mut fight, &g),
            vec![ServerMessage::Info { code: "1174".into(), params: None }, zero_ap(1)]
        );
        // the same cast with another spell is not checked for the neighbour: its own sight rule is off
        let plain = launch_table((1, 3), 0, "0:0:0:0:0");
        assert!(!cast_7(&mut fight, &g, &plain, target).contains(&ServerMessage::ActionRefused));
    }

    #[test]
    fn a_spell_that_needs_sight_is_refused_by_a_wall_or_a_fighter_in_between() {
        let (mut g, mut fight) = open_sight();
        let me = fight.cell_of(1);
        let target = along(&g, me, 1, 2);
        let middle = along(&g, me, 1, 1);
        let table = launch_table((1, 3), 1, "0:0:0:0:0");
        assert!(!cast_7(&mut fight, &g, &table, target).contains(&ServerMessage::ActionRefused), "clear sight");
        fight.fighters[0].ap = 6;
        g.cells[middle as usize].free_sight = false;
        assert_eq!(
            cast_7(&mut fight, &g, &table, target),
            vec![ServerMessage::Info { code: "1174".into(), params: None }, zero_ap(1)]
        );
        g.cells[middle as usize].free_sight = true;
        set_cell(&mut fight, MONSTER, middle);
        assert_eq!(
            cast_7(&mut fight, &g, &table, target),
            vec![ServerMessage::Info { code: "1174".into(), params: None }, zero_ap(1)],
            "a fighter in between blocks too"
        );
    }

    #[test]
    fn a_cast_out_of_the_range_is_refused_with_the_range_and_the_distance() {
        let (g, mut fight) = started();
        let me = fight.cell_of(1);
        let near = next_to(&g, me);
        let table = launch_table((2, 3), 0, "0:0:0:0:0");
        assert_eq!(
            cast_7(&mut fight, &g, &table, near),
            vec![ServerMessage::Info { code: "1171".into(), params: Some("2~3~1".into()) }, zero_ap(1)]
        );
    }

    #[test]
    fn the_caster_range_stat_adds_to_the_maximum_only_when_the_level_allows_it() {
        let (g, mut fight) = started();
        let me = fight.cell_of(1);
        fight.add_buff(1, 1, 117, 2, 2, 900);
        let far = along(&g, me, 1, 3);
        let plain = launch_table((1, 1), 0, "0:0:0:0:0");
        assert_eq!(
            cast_7(&mut fight, &g, &plain, far),
            vec![ServerMessage::Info { code: "1171".into(), params: Some("1~1~3".into()) }, zero_ap(1)],
            "without modifiable_range the stat is not read"
        );
        let modifiable = launch_table((1, 1), 0, "0:0:0:0:1");
        assert!(!cast_7(&mut fight, &g, &modifiable, far).contains(&ServerMessage::ActionRefused), "1 + 2 = 3");
    }

    #[test]
    fn a_spell_waits_for_its_cooldown_and_the_count_down_frees_it() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        let table = launch_table((1, 3), 0, "0:0:0:2:0");
        assert!(!cast_7(&mut fight, &g, &table, c1).contains(&ServerMessage::ActionRefused));
        assert_eq!(cast_7(&mut fight, &g, &table, c1), vec![ServerMessage::ActionRefused], "wait of two");
        fight.end_turn_buffs(1);
        assert_eq!(cast_7(&mut fight, &g, &table, c1), vec![ServerMessage::ActionRefused], "still one turn to wait");
        fight.end_turn_buffs(1);
        assert!(!cast_7(&mut fight, &g, &table, c1).contains(&ServerMessage::ActionRefused));
    }

    #[test]
    fn a_spell_stops_at_its_limit_per_turn_and_per_target() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        let far = along(&g, fight.cell_of(1), 3, 1);
        fight.fighters[0].ap = 9;
        let table = launch_table((1, 3), 0, "0:2:0:0:0");
        assert!(!cast_7(&mut fight, &g, &table, c1).contains(&ServerMessage::ActionRefused));
        assert!(!cast_7(&mut fight, &g, &table, far).contains(&ServerMessage::ActionRefused));
        assert_eq!(cast_7(&mut fight, &g, &table, c1), vec![ServerMessage::ActionRefused], "two per turn");
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        let far = along(&g, fight.cell_of(1), 3, 1);
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].ap = 9;
        let table = launch_table((1, 3), 0, "0:0:1:0:0");
        assert!(!cast_7(&mut fight, &g, &table, c1).contains(&ServerMessage::ActionRefused));
        assert_eq!(cast_7(&mut fight, &g, &table, c1), vec![ServerMessage::ActionRefused], "one per target");
        assert!(!cast_7(&mut fight, &g, &table, far).contains(&ServerMessage::ActionRefused), "another target");
    }

    /// The monster of the test fight with the damage spells 7 and 8 (AP 2) and the table of their launch fields.
    fn monster_with_two_spells(launch: &str) -> (Grid, Fight, SpellTable) {
        let (g, mut fight) = started();
        let table = SpellTable::parse("7:1:2:1:1:0:100,4,4\n8:1:2:1:1:0:100,3,3\n").unwrap();
        let table = table.with_targets(launch).unwrap();
        let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        m.spells = vec![(7, 1), (8, 1)];
        m.ap = 6;
        (g, fight, table)
    }

    /// The first of the spells 7 and 8 (in that order) that the launch rules accept on `cell` for `MONSTER` (spec 44 §29).
    fn first_launchable(fight: &Fight, table: &SpellTable, cell: i32) -> Option<u32> {
        [7u32, 8].into_iter().find(|&spell| {
            table.level(spell, 1).is_some_and(|l| fight.monster_may_launch(MONSTER, spell, l, Some(cell)))
        })
    }

    #[test]
    fn a_monster_skips_a_spell_on_its_wait_and_takes_the_next_one() {
        let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:0:0:2:0\n");
        let hero_cell = fight.cell_of(1);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(7));
        fight.record_monster_cast(MONSTER, 7, hero_cell, 2);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8));
    }

    #[test]
    fn a_monster_respects_the_limit_per_turn_and_per_target() {
        let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:1:0:0:0\n8:1:-:-:0:0:0:1:0:0\n");
        let hero_cell = fight.cell_of(1);
        fight.record_monster_cast(MONSTER, 7, hero_cell, 0);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "one per turn");
        let (g, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:0:1:0:0\n");
        let other = g.neighbor(hero_cell, 1, true);
        fight.record_monster_cast(MONSTER, 7, hero_cell, 0);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "one per target");
        assert_eq!(first_launchable(&fight, &table, other), Some(7), "another cell is fine");
    }

    #[test]
    fn a_monster_wait_of_one_blocks_its_turn_and_frees_it_at_the_next() {
        // spec 44 §84: the wait of one blocks the rest of the caster's turn, and the turn's end forgets it
        let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:0:0:1:0\n");
        let hero_cell = fight.cell_of(1);
        fight.record_monster_cast(MONSTER, 7, hero_cell, 1);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "the wait of one blocks spell 7 this turn");
        fight.end_turn_buffs(MONSTER);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(7), "free at the next turn");
    }

    #[test]
    fn a_monster_wait_of_two_blocks_the_next_turn_too_and_frees_it_after_it() {
        // spec 44 §84: the wait of two blocks the caster's next turn and goes at the end of that turn
        let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:0:0:2:0\n");
        let hero_cell = fight.cell_of(1);
        fight.record_monster_cast(MONSTER, 7, hero_cell, 2);
        fight.end_turn_buffs(MONSTER);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "still waiting at the next turn");
        fight.end_turn_buffs(MONSTER);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(7), "free after that turn");
    }

    #[test]
    fn a_monster_per_turn_limit_counts_the_casts_that_still_wait_across_turns() {
        // spec 44 §84: a cast with a wait of two still counts against the limit of one per turn in the next turn
        let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:1:0:2:0\n");
        let hero_cell = fight.cell_of(1);
        fight.record_monster_cast(MONSTER, 7, hero_cell, 2);
        fight.end_turn_buffs(MONSTER);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "one per turn, still counted");
        fight.end_turn_buffs(MONSTER);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(7), "the cast is forgotten after its wait");
    }

    #[test]
    fn a_monster_cast_with_no_wait_counts_for_the_rest_of_its_turn_only() {
        // spec 44 §84: a wait of zero counts against the limit per turn until the end of the caster's turn
        let (_, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:1:0:0:0\n");
        let hero_cell = fight.cell_of(1);
        fight.record_monster_cast(MONSTER, 7, hero_cell, 0);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(8), "counted for the rest of the turn");
        fight.end_turn_buffs(MONSTER);
        assert_eq!(first_launchable(&fight, &table, hero_cell), Some(7), "forgotten at the end of the turn");
    }

    #[test]
    fn a_monster_reaches_with_its_range_stat_when_the_level_allows_it() {
        let (g, mut fight, table) = monster_with_two_spells("7:1:-:-:0:0:0:0:0:1\n");
        let hero_cell = fight.cell_of(1);
        let from = cells().into_iter().find(|&c| g.distance(c, hero_cell) == 2).unwrap();
        set_cell(&mut fight, MONSTER, from);
        let l = table.level(7, 1).unwrap();
        let reach = |fight: &Fight| fight.reach_ok(&g, MONSTER, from, hero_cell, l);
        assert!(!reach(&fight), "the level's range of 1 does not reach two cells");
        fight.add_buff(MONSTER, MONSTER, 117, 2, 2, 900);
        assert!(reach(&fight), "the range stat of 2 adds to the maximum");
    }

    #[test]
    fn a_monster_cast_is_recorded_against_the_fighter_on_the_cell() {
        let (_, mut fight, _) = monster_with_two_spells("");
        let hero_cell = fight.cell_of(1);
        fight.record_monster_cast(MONSTER, 7, hero_cell, 3);
        assert_eq!(fight.launches(MONSTER, 7), vec![Launch { spell: 7, target: Some(1), cooldown: 3 }]);
    }

    #[test]
    fn a_spell_costs_ap_hits_a_monster_and_a_fight_without_monsters_is_won() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 10);
        set_life(&mut fight, MONSTER - 1, 0);
        let out = fight.cast(1, &g, 7, c1, &SpellTable::default(), &[]);
        assert!(out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 })));
        assert!(out.contains(&game(Some(1), FightAction::Ap { target: 1, delta: -3 })));
        assert_eq!(fight.fighters[0].ap, 6 - SPELL_AP);
        assert_eq!(fight.outcome(), Some(0));
        assert!(matches!(
            fight.end_for(1, &[Ending { hero: 1, gain: Gain::default(), who: who(), items: Vec::new() }]),
            ServerMessage::FightEnded { .. }
        ));
    }

    #[test]
    fn a_spell_needs_a_cell_of_the_map_in_range_and_the_ap_not_a_fighter_on_it() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        // an empty cell in range is a valid target (the effects choose whom they hit): the AP is spent
        assert_ne!(fight.cast(1, &g, 7, c1, &SpellTable::default(), &[]), vec![ServerMessage::ActionRefused]);
        assert_eq!(fight.fighters[0].ap, 6 - SPELL_AP);
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].ap = 2;
        assert_eq!(
            fight.cast(1, &g, 7, c1, &SpellTable::default(), &[]),
            vec![ServerMessage::Info { code: "1170".into(), params: Some("2~3".into()) }, zero_ap(1)],
            "not enough AP"
        );
        assert_eq!(life_of(&fight, MONSTER), 50);
    }

    fn buffing_monster(fight: &mut Fight, ia: u8) -> SpellTable {
        let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        f.ia = ia;
        f.spells = vec![(9, 1)];
        SpellTable::parse("9:1:2:0:0:0:118,5,5,3,100,0d0+0\n").unwrap().with_types("9:1\n").unwrap()
    }

    #[test]
    fn a_monster_buff_that_fails_sends_302_and_is_not_recorded() {
        let (g, mut fight) = started();
        let table = buffing_monster(&mut fight, 1).with_criticals("9:1:0:1:0:0:-:-:-\n").unwrap();
        let out = fight.pass(1, &g, &table);
        let text = format!("{out:?}");
        assert!(text.contains("kind: 302"), "the buff fails (GA302): {text}");
        assert!(!text.contains("kind: 118"), "the buff effect is not applied");
        let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert!(monster.buffs.is_empty(), "no buff on the monster");
        assert!(fight.launches(MONSTER, 9).is_empty(), "no launch record");
    }

    #[test]
    fn ia_1_repeats_a_zero_ap_buff_until_the_loop_guard_stops_it() {
        // Ours: the game repeats a cast without spending a count, so a spell that costs no AP and has no other
        // limit repeats; only the loop guard IA1_STEP_CAP ends the turn (spec 44 §29, choice c).
        let (g, mut fight) = started();
        buffing_monster(&mut fight, 1);
        let table = SpellTable::parse("9:1:0:0:0:0:118,5,5,3,100,0d0+0\n").unwrap().with_types("9:1\n").unwrap();
        let out = fight.pass(1, &g, &table);
        let casts = format!("{out:?}").matches("kind: 300").count();
        // the first step is the idle phase 0 (spec 44 §27), so the cast comes on step 2 and each later step repeats it
        assert_eq!(casts, super::IA1_STEP_CAP as usize - 1, "one cast per step after the idle one, up to the guard");
    }

    #[test]
    fn ia_1_buffs_itself_before_it_acts_and_repeats_the_buff_while_the_ap_pays() {
        let (g, mut fight) = started();
        let table = buffing_monster(&mut fight, 1);
        let out = fight.pass(1, &g, &table);
        let text = format!("{out:?}");
        assert!(text.contains("kind: 300, fields: [\"-2000\""), "the monster casts its buff (GA300): {text}");
        assert!(text.contains("kind: 118"), "the buff effect is applied");
        assert!(text.contains("\"-2000,-2\""), "2 AP paid");
        // the game does not filter a buff the fighter carries (spec 44 §29, choice e, removed): the buff is cast
        // again while the AP pays, 6 AP at 2 each
        let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert_eq!(monster.buffs.iter().filter(|b| b.spell == 9).count(), 3);
        assert_eq!(monster.ap, 0);
    }

    #[test]
    fn ia_1_buffs_an_ally_in_range_when_it_has_no_buff_on_itself() {
        let (g, mut fight) = started();
        let table = SpellTable::parse("9:1:2:0:0:0:118,5,5,3,100,0d0+0\n10:1:2:1:3:0:118,5,5,3,100,0d0+0\n")
            .unwrap()
            .with_types("9:1\n10:1\n")
            .unwrap();
        let near = next_to(&g, fight.cell_of(MONSTER));
        set_cell(&mut fight, FIRST_MONSTER_ID - 1, near);
        let buyer = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        buyer.ia = 1;
        buyer.spells = vec![(10, 1)];
        let out = fight.pass(1, &g, &table);
        assert!(format!("{out:?}").contains("kind: 300"), "the buyer casts");
        let ally = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap();
        // no filter for a buff already carried (spec 44 §29, choice e, removed): the buyer repeats it while its AP pays
        assert_eq!(
            ally.buffs.iter().filter(|b| b.spell == 10).count(),
            3,
            "the ally got the buff 3 times: 6 AP at 2 each"
        );
        let buyer = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert!(buyer.buffs.iter().all(|b| b.spell != 10), "not on itself");
    }

    #[test]
    fn ia_1_repeats_its_attack_on_the_same_cell_while_the_ap_pays() {
        let (g, mut fight) = started();
        let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
        let hero_cell = fight.cell_of(1);
        set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
        let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        monster.ia = 1;
        monster.spells = vec![(11, 1)];
        fight.pass(1, &g, &table);
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().ap, 0, "three casts of 2 AP from 6");
        assert_eq!(life_of(&fight, 1), 50 - 3 * 4, "each cast hits for 4 (the character had 50)");
    }

    #[test]
    fn ia_1_hits_an_adjacent_enemy_without_walking() {
        let (g, mut fight) = started();
        let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
        let hero_cell = fight.cell_of(1);
        let near = next_to(&g, hero_cell);
        set_cell(&mut fight, MONSTER, near);
        let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        monster.ia = 1;
        monster.spells = vec![(11, 1)];
        let out = fight.pass(1, &g, &table);
        let text = format!("{out:?}");
        assert!(text.contains("kind: 300"), "the monster casts on the hero from where it stands");
        assert!(!text.contains("Movement { action: 1, actor: -2000"), "no walk before the cast");
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().ap, 0, "the repeats spend the 6 AP");
    }

    #[test]
    fn ia_1_goes_for_the_nearest_enemy_not_for_the_character() {
        let (g, mut fight) = started();
        let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
        // the second monster is out of the fight, so only the character and our summon can be hit
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().life = 0;
        let summon_cell = next_to(&g, fight.cell_of(MONSTER));
        let sheet = Sheet {
            look: Look::default(),
            level: 1,
            life: 30,
            ap: 6,
            mp: 3,
            initiative: 1,
            resistances: [0; 7],
            characteristics: None,
            numbers: None,
            spells: Vec::new(),
            reward: Default::default(),
            drops: Vec::new(),
            ia: 0,
        };
        let summon = fight.summon(1, &sheet, summon_cell).expect("a summon");
        let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        monster.ia = 1;
        monster.spells = vec![(11, 1)];
        let hero_life = fight.fighters.iter().find(|f| f.id == 1).unwrap().life;
        fight.pass(1, &g, &table);
        assert_eq!(fight.fighters.iter().find(|f| f.id == 1).unwrap().life, hero_life, "the character is not hit");
        assert!(fight.fighters.iter().find(|f| f.id == summon).unwrap().life < 30, "the nearest enemy is hit");
    }

    /// A table with the attack `11` (type 0, reach 1, 2 AP, 4 damage) and the buff `9` (type 1, range 0, 2 AP).
    fn ia_1_table() -> SpellTable {
        SpellTable::parse(
            "9:1:2:0:0:0:118,5,5,3,100,0d0+0\n\
             11:1:2:1:1:0:100,4,4,0,100,0d0+0\n",
        )
        .unwrap()
        .with_types("9:1\n11:0\n")
        .unwrap()
    }

    /// Puts the monster `MONSTER` to play with the spells `spells` as IA 1.
    fn ia_1_monster(fight: &mut Fight, spells: Vec<(u32, u8)>) {
        let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        monster.ia = 1;
        monster.spells = spells;
    }

    #[test]
    fn ia_1_buffs_itself_first_and_repeats_the_buff_while_the_ap_pays() {
        let (g, mut fight) = started();
        let table = ia_1_table();
        let hero_cell = fight.cell_of(1);
        set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
        // the other monster is out of the fight: a buff would send the monster walking to it (the low list, spec 44 §29)
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().life = 0;
        ia_1_monster(&mut fight, vec![(9, 1), (11, 1)]);
        let out = fight.pass(1, &g, &table);
        let text = format!("{out:?}");
        assert!(text.contains("fields: [\"-2000\", \"9,"), "the buff is cast");
        assert!(!text.contains("fields: [\"-2000\", \"11,"), "the buff repeats while the AP pays: no attack");
        let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert_eq!(monster.buffs.iter().filter(|b| b.spell == 9).count(), 3, "6 AP at 2 each");
        assert_eq!(monster.ap, 0);
        assert_eq!(life_of(&fight, 1), 50, "no attack reached");
    }

    #[test]
    fn ia_1_puts_the_fighter_in_path_order_with_itself_first() {
        let (g, mut fight) = started();
        let hero_cell = fight.cell_of(1);
        let ally = FIRST_MONSTER_ID - 1;
        // the monster two cells from the character: its path to the character is 2, to the ally beside it 1
        let monster_cell = cells().into_iter().find(|&c| g.distance(c, hero_cell) == 2).unwrap();
        set_cell(&mut fight, MONSTER, monster_cell);
        let beside =
            cells().into_iter().find(|&c| (g.distance(c, monster_cell) == 1) && g.distance(c, hero_cell) >= 2).unwrap();
        set_cell(&mut fight, ally, beside);
        let order = fight.ia1_ranked(&g, MONSTER, false);
        assert_eq!(order[0], MONSTER, "the monster itself is at path 0");
        let at = |id| order.iter().position(|&x| x == id).unwrap();
        assert!(at(ally) < at(1), "the ally beside the monster (path 1) comes before the character (longer path)");
    }

    #[test]
    fn ia_1_hits_a_friend_next_to_it_when_the_friend_flag_is_off() {
        let (g, mut fight) = started();
        let table = ia_1_table();
        let ally = FIRST_MONSTER_ID - 1;
        let monster_cell = cells().into_iter().find(|&c| g.distance(c, fight.cell_of(1)) >= 4).unwrap();
        set_cell(&mut fight, MONSTER, monster_cell);
        let beside = next_to(&g, monster_cell);
        set_cell(&mut fight, ally, beside);
        let before = life_of(&fight, ally);
        ia_1_monster(&mut fight, vec![(11, 1)]);
        fight.pass(1, &g, &table);
        assert!(life_of(&fight, ally) < before, "the friend next to it is the first in reach and it hits it");
    }

    #[test]
    fn ia_1_friend_flag_skips_allies_in_its_attack_list() {
        let (g, mut fight) = started();
        let table = ia_1_table();
        let ally = FIRST_MONSTER_ID - 1;
        let neighbours = |c: i32| -> Vec<i32> {
            (0..8u8).map(|d| g.neighbor(c, d, true)).filter(|&n| n >= 0 && g.distance(n, c) == 1).collect()
        };
        // a cell far from the character with two neighbours of its own: the ally on one, the character on the other
        let monster_cell =
            cells().into_iter().find(|&c| g.distance(c, fight.cell_of(1)) >= 4 && neighbours(c).len() >= 2).unwrap();
        set_cell(&mut fight, MONSTER, monster_cell);
        let free = neighbours(monster_cell);
        set_cell(&mut fight, ally, free[0]);
        set_cell(&mut fight, 1, free[1]);
        ia_1_monster(&mut fight, vec![(11, 1)]);
        let goals = |items: Vec<Ia1Item>| -> Vec<i64> {
            items
                .into_iter()
                .map(|item| match item {
                    Ia1Item::Cast { goal, .. } => goal,
                    Ia1Item::Walk { goal, .. } => goal,
                    Ia1Item::TeleportCast { goal, .. } => goal,
                })
                .collect()
        };
        let open = goals(fight.ia1_attack_items(&g, &table, MONSTER, false));
        assert!(
            open.contains(&ally) && open.contains(&1),
            "with the flag off the ally and the character are in the list"
        );
        let closed = goals(fight.ia1_attack_items(&g, &table, MONSTER, true));
        assert_eq!(closed, vec![1], "with the flag on only the enemy stays in the list");
    }

    #[test]
    fn ia_1_with_no_attack_in_reach_walks_on_its_last_step_and_does_not_cast_after() {
        let (g, mut fight) = started();
        let table = ia_1_table();
        let hero_cell = fight.cell_of(1);
        let far = cells()
            .into_iter()
            .find(|&c| g.distance(c, hero_cell) == 4 && fight.fighters.iter().all(|f| f.cell != c))
            .unwrap();
        set_cell(&mut fight, MONSTER, far);
        ia_1_monster(&mut fight, vec![(11, 1)]);
        let out = fight.pass(1, &g, &table);
        assert!(!format!("{out:?}").contains("kind: 300"), "no cast: the attack phase came before the walk");
        let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert!(g.distance(monster.cell, hero_cell) < 4, "it walked towards the nearest foe");
        assert_eq!(monster.ap, 6, "no AP spent");
    }

    #[test]
    fn ia_1_with_nothing_to_cast_walks_on_the_fourth_step_of_its_turn() {
        let (g, mut fight) = started();
        let table = ia_1_table();
        let hero_cell = fight.cell_of(1);
        let far = cells()
            .into_iter()
            .find(|&c| g.distance(c, hero_cell) == 4 && fight.fighters.iter().all(|f| f.cell != c))
            .unwrap();
        set_cell(&mut fight, MONSTER, far);
        ia_1_monster(&mut fight, Vec::new());
        fight.pass(1, &g, &table);
        let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert!(monster.mp < 3, "the walk of the fourth step spent MP");
    }

    #[test]
    fn ia_2_and_ia_3_heal_a_hurt_ally_in_phase_4() {
        // spec 44 §35 (phase 4, the game's HealFighterMind): the ally next to the monster is healed by 10
        let table = SpellTable::parse("12:1:2:1:3:0:108,10,10,0,100,0d0+0\n").unwrap().with_types("12:3\n").unwrap();
        let run = |ia: u8| {
            let (g, mut fight) = started();
            let ally = FIRST_MONSTER_ID - 1;
            let near = next_to(&g, fight.cell_of(MONSTER));
            set_cell(&mut fight, ally, near);
            set_life(&mut fight, ally, 20);
            ia_2_monster(&mut fight, vec![(12, 1)], 6, 3);
            fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = ia;
            fight.pass(1, &g, &table);
            fight.fighters.iter().find(|f| f.id == ally).unwrap().life
        };
        assert_eq!(
            run(2),
            50,
            "IA 2 heals the hurt ally in phase 4 each time the AP pays: 6 AP, 3 heals (spec 44 §35)"
        );
        assert_eq!(run(3), 50, "IA 3 heals too (spec 44 §35)");
        assert_eq!(run(1), 20, "IA 1 does not heal");
    }

    #[test]
    fn a_monster_heals_itself_and_never_goes_above_its_maximum() {
        // spec 44 §35: the monster is its own candidate (path 0); a heal stops at the maximum life
        let (g, mut fight) = started();
        let table = healing_monster(&mut fight);
        set_life(&mut fight, MONSTER, 55);
        ia_2_monster(&mut fight, vec![(9, 1)], 6, 3);
        fight.pass(1, &g, &table);
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().life, 60, "capped at max_life");
    }

    #[test]
    fn a_full_life_monster_is_no_candidate_and_the_hurt_ally_gets_the_heal() {
        // spec 44 §35: only the fighters below their maximum are candidates
        let (g, mut fight) = started();
        let table = healing_monster(&mut fight);
        let ally = FIRST_MONSTER_ID - 1;
        let near = next_to(&g, fight.cell_of(MONSTER));
        set_cell(&mut fight, ally, near);
        for f in fight.fighters.iter_mut().filter(|f| f.team == 1 && f.id != MONSTER) {
            f.max_life = 60;
        }
        set_life(&mut fight, ally, 20);
        ia_2_monster(&mut fight, vec![(9, 1)], 6, 3);
        fight.pass(1, &g, &table);
        assert_eq!(fight.fighters.iter().find(|f| f.id == ally).unwrap().life, 50, "3 heals of 10 with 6 AP");
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().life, 60);
    }

    #[test]
    fn a_hurt_ally_out_of_reach_is_healed_after_a_walk_in_phase_4() {
        // spec 44 §35, low list: the monster walks into reach of the ally and then casts the heal of range 0 to 1
        let table = SpellTable::parse("12:1:2:0:1:0:108,10,10,0,100,0d0+0\n").unwrap().with_types("12:3\n").unwrap();
        let (g, mut fight) = started();
        let ally = FIRST_MONSTER_ID - 1;
        let far = cells().into_iter().find(|&c| g.distance(fight.cell_of(MONSTER), c) == 5).unwrap();
        set_cell(&mut fight, ally, far);
        set_life(&mut fight, ally, 20);
        ia_2_monster(&mut fight, vec![(12, 1)], 6, 6);
        fight.pass(1, &g, &table);
        assert_eq!(
            fight.fighters.iter().find(|f| f.id == ally).unwrap().life,
            50,
            "walk, then 3 heals with the AP left"
        );
    }

    #[test]
    fn ia_2_and_ia_3_attack_a_foe_in_reach_before_they_heal_an_ally() {
        for ia in [2u8, 3] {
            // Spell 7 hits for 4 from 2 to 3 cells; spell 12 heals for 10 from 1 to 3 cells. Each costs 3 AP and the monster
            // has 3: only one of them can be cast this turn.
            let table = SpellTable::parse("7:1:3:2:3:0:100,4,4\n12:1:3:1:3:0:108,10,10\n")
                .unwrap()
                .with_types("7:0\n12:3\n")
                .unwrap();
            let (g, mut fight) = started();
            let stand = cells().into_iter().find(|&c| g.distance(200, c) == 2).unwrap();
            set_cell(&mut fight, MONSTER, stand);
            // The other monster is the hurt ally: out of the character's reach and without MP, so it does nothing.
            let ally = FIRST_MONSTER_ID - 1;
            let beside = cells().into_iter().find(|&c| g.distance(stand, c) == 1 && g.distance(200, c) >= 2).unwrap();
            set_cell(&mut fight, ally, beside);
            set_life(&mut fight, ally, 20);
            fight.fighters.iter_mut().find(|f| f.id == ally).unwrap().mp = 0;
            let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
            monster.ia = ia;
            monster.spells = vec![(7, 1), (12, 1)];
            monster.max_ap = 3;
            fight.pass(1, &g, &table);
            assert_eq!(life_of(&fight, 1), 46, "the attack in reach is cast first, and only it hits");
            assert_eq!(life_of(&fight, ally), 20, "the heal waits: the monster has AP for one spell");
            if ia == 3 {
                // IA 3 phase 6 (spec 44 §33): with MP left after the cast, it walks away from the nearest foe
                assert!(g.distance(fight.cell_of(MONSTER), 200) > 2, "IA 3 walks away with the MP it has left");
            } else {
                // IA 2 phase 6 (spec 44 §32): with MP left after the cast, it walks next to the nearest foe
                assert_eq!(
                    g.distance(fight.cell_of(MONSTER), 200),
                    1,
                    "IA 2 walks to the hero with the MP it has left"
                );
            }
        }
    }

    /// Puts the monster `MONSTER` to play with the spells `spells` as IA 2 (spec 44 §32).
    fn ia_2_monster(fight: &mut Fight, spells: Vec<(u32, u8)>, ap: i64, mp: i64) {
        let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        monster.ia = 2;
        monster.spells = spells;
        // the turn start gives the points of the maximum (plus the buffs), so the maximum is set
        monster.max_ap = ap;
        monster.max_mp = mp;
    }

    #[test]
    fn ia_2_repeats_its_attack_on_the_same_cell_while_the_ap_pays() {
        let (g, mut fight) = started();
        // a type 0 attack of 2 AP, 4 damage, range 1: three casts pay 6 AP, and the repeats spend no step
        let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
        let hero_cell = fight.cell_of(1);
        set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
        ia_2_monster(&mut fight, vec![(11, 1)], 6, 0);
        let hero_before = life_of(&fight, 1);
        fight.pass(1, &g, &table);
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().ap, 0, "the repeats spend the 6 AP");
        assert_eq!(hero_before - life_of(&fight, 1), 12, "three hits of 4 on the hero");
    }

    #[test]
    fn ia_2_walks_to_the_nearest_foe_when_it_has_no_spell() {
        // phase 6 (spec 44 §32): with no spell, it walks until it stands next to the nearest foe
        let (g, mut fight) = started();
        let table = SpellTable::parse("").unwrap();
        let far = cells().into_iter().find(|&c| g.distance(200, c) == 4).unwrap();
        set_cell(&mut fight, MONSTER, far);
        ia_2_monster(&mut fight, Vec::new(), 6, 3);
        fight.pass(1, &g, &table);
        assert_eq!(g.distance(fight.cell_of(MONSTER), 200), 1, "it walked three cells and stands next to the hero");
    }

    #[test]
    fn ia_2_walks_into_reach_and_casts_as_a_low_priority_attack() {
        // phase 5 (spec 44 §8 and §32): no attack reaches from where it stands, so it walks to a cell that reaches and casts
        let (g, mut fight) = started();
        let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
        let far = cells().into_iter().find(|&c| g.distance(200, c) == 3).unwrap();
        set_cell(&mut fight, MONSTER, far);
        ia_2_monster(&mut fight, vec![(11, 1)], 6, 3);
        let hero_before = life_of(&fight, 1);
        fight.pass(1, &g, &table);
        assert!(hero_before > life_of(&fight, 1), "the walk ends next to the hero and the cast hits");
        assert_eq!(g.distance(fight.cell_of(MONSTER), 200), 1, "it casts from a cell in reach");
    }

    #[test]
    fn ia_2_buffs_itself_in_phase_2_and_the_buff_spends_the_ap_before_the_attack() {
        let (g, mut fight) = started();
        // a self buff of range 0 (type 1, 2 AP) and an attack of 2 AP (type 0): the buff comes first, and its 2 AP are all
        let table = SpellTable::parse(
            "20:1:2:0:0:0:118,5,5,3,100,0d0+0\n\
             11:1:2:1:1:0:100,4,4,0,100,0d0+0\n",
        )
        .unwrap()
        .with_types("20:1\n11:0\n")
        .unwrap();
        let hero_cell = fight.cell_of(1);
        set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
        ia_2_monster(&mut fight, vec![(20, 1), (11, 1)], 2, 0);
        let hero_before = life_of(&fight, 1);
        fight.pass(1, &g, &table);
        let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert!(monster.buffs.iter().any(|b| b.spell == 20), "the self buff is on it");
        assert_eq!(life_of(&fight, 1), hero_before, "the 2 AP went to the buff: no attack this turn");
    }

    #[test]
    fn ia_3_walks_away_in_phase_6_and_ia_2_walks_towards_the_foe() {
        // spec 44 §32 and §33: with nothing to cast, IA 2 walks to the nearest foe and IA 3 walks away from it
        let run = |ia: u8| {
            let (g, mut fight) = started();
            let table = SpellTable::parse("").unwrap();
            let near = cells().into_iter().find(|&c| g.distance(200, c) == 2).unwrap();
            set_cell(&mut fight, MONSTER, near);
            ia_2_monster(&mut fight, Vec::new(), 6, 3);
            fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ia = ia;
            fight.pass(1, &g, &table);
            g.distance(fight.cell_of(MONSTER), 200)
        };
        assert_eq!(run(2), 1, "IA 2 walks next to the hero");
        assert!(run(3) > 2, "IA 3 walks away from the hero");
    }

    #[test]
    fn ia_2_with_no_ap_and_no_mp_does_nothing() {
        let (g, mut fight) = started();
        let table = SpellTable::parse("11:1:2:1:1:0:100,4,4,0,100,0d0+0\n").unwrap().with_types("11:0\n").unwrap();
        let hero_cell = fight.cell_of(1);
        set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
        ia_2_monster(&mut fight, vec![(11, 1)], 0, 0);
        let hero_before = life_of(&fight, 1);
        let out = fight.pass(1, &g, &table);
        assert_eq!(life_of(&fight, 1), hero_before, "no cast without AP");
        assert!(!format!("{out:?}").contains("kind: 300"), "no spell cast message");
    }

    /// A monster of the test fight with the summon spell `9` (effect 181 of monster 39 or 40, grade 1 or 2, one AP,
    /// reach 0 to 30) and the AI `ia`; the summon sheets are the test sheet.
    fn summoning_monster(fight: &mut Fight, ia: u8) -> SpellTable {
        let sheet = members()[0].2.clone();
        let sheets: BTreeMap<(u32, u8), Sheet> = [((39, 1), sheet.clone()), ((40, 2), sheet)].into_iter().collect();
        let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        f.ia = ia;
        f.spells = vec![(9, 1)];
        // a grade that may have one summon (its effect 182, from)
        f.stats.add(182, 1);
        let table = SpellTable::parse("9:1:1:0:30:0:181,39:40,1:2\n").unwrap();
        fight.summon_sheets = sheets;
        table
    }

    #[test]
    fn a_summon_that_fails_sends_302_and_summons_nothing() {
        let (g, mut fight) = started();
        let table = summoning_monster(&mut fight, 2).with_criticals("9:1:0:1:0:0:-:-:-\n").unwrap();
        let stand = cells().into_iter().find(|&c| g.distance(200, c) == 4).unwrap();
        set_cell(&mut fight, MONSTER, stand);
        let ally = FIRST_MONSTER_ID - 1;
        fight.fighters.iter_mut().find(|f| f.id == ally).unwrap().mp = 0;
        set_cell(&mut fight, ally, cells().into_iter().find(|&c| g.distance(200, c) == 9).unwrap());
        let out = fight.pass(1, &g, &table);
        assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 302, .. })), "GA;302");
        assert!(fight.fighters.iter().all(|f| f.summoner != Some(MONSTER)), "no summon");
        assert!(fight.launches(MONSTER, 9).is_empty(), "no launch record");
    }

    #[test]
    fn the_summon_cell_is_drawn_among_the_free_cells_in_reach_and_nothing_else_comes_out() {
        // spec 44 §37: the summon reaches 4 to 5 cells, the hero stands 4 from the monster, and the anchor is the hero
        let (g, mut fight) = started();
        let _ = summoning_monster(&mut fight, 2);
        let table = SpellTable::parse("9:1:1:4:5:0:181,39:40,1:2\n").unwrap();
        let stand = cells().into_iter().find(|&c| g.distance(200, c) == 4).unwrap();
        set_cell(&mut fight, MONSTER, stand);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ap = 6;
        let ally = FIRST_MONSTER_ID - 1;
        set_cell(&mut fight, ally, cells().into_iter().find(|&c| g.distance(200, c) == 9).unwrap());
        let free: Vec<i32> = (0..8)
            .map(|d| g.neighbor(200, d, true))
            .filter(|&c| c >= 0 && c != stand && g.walkable(c, true) && c != fight.cell_of(ally))
            .collect();
        let valid: std::collections::BTreeSet<i32> =
            free.iter().copied().filter(|&c| (4..=5).contains(&g.distance(stand, c))).collect();
        let invalid = free.len() - valid.len();
        assert!(!valid.is_empty() && invalid > 0, "the test needs both kinds of free cells");
        let mut seen = std::collections::BTreeSet::new();
        for n in 0..300 {
            for (_, _, cell) in fight.summon_items(&g, &table, MONSTER, n) {
                seen.insert(cell);
            }
        }
        assert_eq!(seen, valid, "every valid free cell can come out and no other one does (spec 44 §37)");
    }

    #[test]
    fn ia_2_summons_next_to_the_nearest_foe_once_while_it_has_room_and_ia_1_does_not() {
        let run = |ia: u8| {
            let (g, mut fight) = started();
            let table = summoning_monster(&mut fight, ia);
            let stand = cells().into_iter().find(|&c| g.distance(200, c) == 4).unwrap();
            set_cell(&mut fight, MONSTER, stand);
            let ally = FIRST_MONSTER_ID - 1;
            fight.fighters.iter_mut().find(|f| f.id == ally).unwrap().mp = 0;
            set_cell(&mut fight, ally, cells().into_iter().find(|&c| g.distance(200, c) == 9).unwrap());
            fight.pass(1, &g, &table);
            let summons: Vec<(i64, i32)> =
                fight.fighters.iter().filter(|f| f.summoner == Some(MONSTER)).map(|f| (f.id, f.cell)).collect();
            (g, fight, table, summons)
        };
        let (g, mut fight, table, summons) = run(2);
        assert_eq!(summons.len(), 1, "IA 2 summons one");
        assert_eq!(g.distance(summons[0].1, 200), 1, "the summon stands next to the character, the nearest foe");
        // with its summon alive, the next turn makes no second one
        fight.pass(1, &g, &table);
        assert_eq!(fight.fighters.iter().filter(|f| f.summoner == Some(MONSTER)).count(), 1, "room is full");
        let (_, _, _, summons) = run(3);
        assert_eq!(summons.len(), 1, "IA 3 summons as IA 2 does");
        let (_, _, _, summons) = run(1);
        assert!(summons.is_empty(), "IA 1 has no summon step");
    }

    #[test]
    fn a_monster_whose_ai_is_not_ported_keeps_the_current_behaviour() {
        let (g, mut fight) = started();
        let table = buffing_monster(&mut fight, 0);
        let out = fight.pass(1, &g, &table);
        assert!(!format!("{out:?}").contains("kind: 300"), "no buff cast");
        let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert!(monster.buffs.is_empty());
    }

    #[test]
    fn a_known_spell_costs_its_level_ap_and_hits_within_its_range_and_its_draw() {
        let table = SpellTable::parse("7:2:2:1:2:0:100,4,4\n7:1:3:1:1:0:-\n").unwrap();
        let known = [Starting { spell: 7, level: 2, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 10);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert!(out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -4 })));
        assert!(out.contains(&game(Some(1), FightAction::Ap { target: 1, delta: -2 })));
        assert!(out.contains(&game(
            Some(1),
            FightAction::SpellCast {
                caster: 1,
                spell: 7,
                cell: CellId(c1 as u16),
                animation: 0,
                level: 2,
                critical: false,
                infos: String::new(),
            }
        )));
        assert_eq!(life_of(&fight, MONSTER), 6);
        assert_eq!(fight.fighters[0].ap, 6 - 2);
    }

    #[test]
    fn a_spell_the_character_does_not_know_or_that_is_out_of_range_or_costs_more_is_refused() {
        let table = SpellTable::parse("7:1:3:1:1:0:100,4,4\n9:1:1:1:1:0:-\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        assert_eq!(fight.cast(1, &g, 9, c1, &table, &known), vec![ServerMessage::ActionRefused], "not known");
        let far = g.neighbor(g.neighbor(200, 3, true), 3, true);
        assert!(g.distance(200, far) > 1, "the cell must be out of range");
        set_cell(&mut fight, MONSTER, far);
        let distance = g.distance(200, far);
        let out_of_range =
            vec![ServerMessage::Info { code: "1171".into(), params: Some(format!("1~1~{distance}")) }, zero_ap(1)];
        assert_eq!(fight.cast(1, &g, 7, far, &table, &known), out_of_range, "out of range");
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].ap = 2;
        let no_ap = vec![ServerMessage::Info { code: "1170".into(), params: Some("2~3".into()) }, zero_ap(1)];
        assert_eq!(fight.cast(1, &g, 7, c1, &table, &known), no_ap, "not enough AP");
        assert_eq!(life_of(&fight, MONSTER), 50);
    }

    #[test]
    fn the_character_dies_under_the_hits_and_the_monsters_win() {
        let (g, mut fight, table) = started_with_a_melee_spell();
        let c3 = g.neighbor(200, 3, true);
        set_cell(&mut fight, MONSTER, c3);
        set_life(&mut fight, 1, 4);
        let out = fight.pass(1, &g, &table);
        assert!(out.contains(&game(Some(1), FightAction::Life { source: MONSTER, target: 1, delta: -4 })));
        assert_eq!(fight.outcome(), Some(1));
        assert!(matches!(fight.states(), ServerMessage::FighterStates(v) if v.contains(&FighterTurnState::Dead(1))));
        assert!(
            !out.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id: 1, .. })),
            "no turn of the character after the end"
        );
    }

    #[test]
    fn a_monster_with_a_damage_spell_walks_into_its_range_and_casts_it() {
        let g = grid();
        let table = SpellTable::parse("7:1:3:2:3:0:100,4,4\n").unwrap().with_types("7:0\n").unwrap();
        let mut members = members();
        members[0].2.spells = vec![(7, 1)];
        // ranged casts walk into reach only in IA 2 and IA 3 (spec 44 §29): IA 1 only hits next to it
        members[0].2.ia = 2;
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members, &cells()).unwrap();
        fight.set_ready(1, true);
        let far: Vec<i32> = cells().into_iter().filter(|&c| g.distance(200, c) == 6).collect();
        let farther: Vec<i32> = cells().into_iter().filter(|&c| g.distance(200, c) >= 8).collect();
        set_cell(&mut fight, MONSTER, far[0]);
        set_cell(&mut fight, MONSTER - 1, farther[0]);
        fight.pass(1, &g, &table);
        let d = g.distance(fight.cell_of(MONSTER), 200);
        assert!((2..=3).contains(&d), "the monster stands at distance {d}");
        // the monster has 6 AP (its maximum): the walk-in cast repeats on the same cell while the AP pays (spec 44 §32)
        assert_eq!(life_of(&fight, 1), 42, "two casts of 4 on the character, and nothing else reached it");
        let monster = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert_eq!(monster.ap, 0, "the two casts spent the 6 AP");
    }

    #[test]
    fn a_monster_too_close_for_its_spell_does_not_step_back_yet() {
        // spec 44 §32: the step back of the old chain is not in the game's read, so IA 2 leaves it out
        let g = grid();
        // Spell 7 has a minimum range of 2: from the character's neighbour the monster must step back first.
        let table = SpellTable::parse("7:1:3:2:3:0:100,4,4\n").unwrap().with_types("7:0\n").unwrap();
        let mut members = members();
        members[0].2.spells = vec![(7, 1)];
        // ranged casts walk into reach only in IA 2 and IA 3 (spec 44 §29): IA 1 only hits next to it
        members[0].2.ia = 2;
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members, &cells()).unwrap();
        fight.set_ready(1, true);
        let near: Vec<i32> = cells().into_iter().filter(|&c| g.distance(200, c) == 1).collect();
        let farther: Vec<i32> = cells().into_iter().filter(|&c| g.distance(200, c) >= 8).collect();
        set_cell(&mut fight, MONSTER, near[0]);
        set_cell(&mut fight, MONSTER - 1, farther[0]);
        fight.pass(1, &g, &table);
        let d = g.distance(fight.cell_of(MONSTER), 200);
        assert_eq!(d, 1, "it stays next to the character: no step back is ported");
        assert_eq!(
            life_of(&fight, 1),
            50,
            "the spell does not reach from there, and the monster does not hit by melee"
        );
    }

    #[test]
    fn a_monster_without_a_damage_spell_does_not_hurt() {
        // the game has no hit without a spell
        let g = grid();
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
        fight.set_ready(1, true);
        let next = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, next);
        set_cell(&mut fight, MONSTER - 1, cells().into_iter().find(|&c| g.distance(200, c) >= 8).unwrap());
        fight.pass(1, &g, &SpellTable::parse("").unwrap());
        assert_eq!(life_of(&fight, 1), 50);
    }

    #[test]
    fn a_monster_of_an_ai_not_ported_does_nothing_in_its_turn() {
        // the game's blank AI: the turn ends at once, even with a spell that reaches
        let g = grid();
        let table = SpellTable::parse("7:1:3:1:1:0:100,4,4\n").unwrap();
        let mut members = members();
        for m in &mut members {
            m.2.ia = 0;
            m.2.spells = vec![(7, 1)];
        }
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members, &cells()).unwrap();
        fight.set_ready(1, true);
        set_cell(&mut fight, MONSTER, next_to(&g, 200));
        let before = fight.cell_of(MONSTER - 1);
        let out = fight.pass(1, &g, &table);
        assert_eq!(life_of(&fight, 1), 50);
        assert_eq!(fight.cell_of(MONSTER - 1), before, "no walk either");
        assert!(out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(id) if *id == MONSTER)));
    }

    #[test]
    fn a_fight_is_found_by_its_id_from_another_connection() {
        let registry = std::sync::Mutex::new(crate::fights::Fights::default());
        let (_grid, fight) = started();
        // the connection of the character creates the fight in the registry...
        let id = registry.lock().unwrap().create(fight);
        //... and another connection finds it by its id
        let found = registry.lock().unwrap().get(id).map(|f| (f.heroes.clone(), f.started));
        assert_eq!(found, Some((vec![1], true)));
        // the messages of the fight reach the character through its connection, by character id
        let (outbox, inbox) = std::sync::mpsc::channel();
        let mut presence = crate::presence::Presence::default();
        presence.open(7, outbox);
        presence.join_fight(7, 1);
        presence.send_to_character(1, ServerMessage::FightStarted);
        assert!(matches!(inbox.try_recv(), Ok(ServerMessage::FightStarted)));
        presence.leave_fight(1);
        presence.send_to_character(1, ServerMessage::FightStarted);
        assert!(inbox.try_recv().is_err());
        // the end of the fight takes it out of the registry
        assert!(registry.lock().unwrap().remove(id).is_some());
        assert!(registry.lock().unwrap().get(id).is_none());
    }

    #[test]
    fn a_won_fight_gives_one_share_of_the_group_experience_and_kamas_in_range() {
        let reward = |xp, kamas_min, kamas_max| crate::monsters::Reward { xp, kamas_min, kamas_max };
        let (_grid, mut fight) = started();
        fight.foes = vec![(3, reward(200, 50, 70)), (4, reward(300, 10, 10))];
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        let gain = fight.gain(1, 1);
        assert!((800..=808).contains(&gain.xp), "{gain:?}");
        assert!((60..=80).contains(&gain.kamas), "{gain:?}");
        assert_eq!(gain, fight.gain(1, 1), "the same fight gives the same kamas");
        let ServerMessage::FightEnded { raw, .. } =
            fight.end_for(1, &[Ending { hero: 1, gain, who: who(), items: Vec::new() }])
        else {
            panic!("no GE")
        };
        let end = retro_protocol::fight::read_fight_end(&raw).expect("the end reads back");
        assert_eq!(end.me, 1);
        let e = &end.entries[0];
        let won = (e.name.as_str(), e.level, e.dead, e.xp_min, e.xp, e.xp_max, e.xp_won, e.kamas_won);
        assert_eq!(won, ("Prova", 4, false, 100, 250, 500, gain.xp as i64, gain.kamas as i64), "{raw}");
    }

    #[test]
    fn a_won_fight_rolls_its_drops_from_its_seed_and_the_end_lists_them() {
        use crate::monsters::DropRule;
        // Invented items (not the dump): 9101 always drops (100 %), 9102 never (0 %), 9103 has a ceil over the
        // prospection of 100, 9104 is a job drop (action 1, not rolled), 9105 is a drop of action -2 (once per fight).
        let rule = |model, action, ceil, chance| DropRule { model, action, ceil, chance };
        let (_grid, mut fight) = started();
        fight.foes = vec![(3, crate::monsters::Reward::default()), (4, crate::monsters::Reward::default())];
        fight.drops = vec![
            vec![
                rule(9101, -1, 100, 100_000),
                rule(9102, -1, 100, 0),
                rule(9103, -1, 150, 100_000),
                rule(9104, 1, 100, 100_000),
                rule(9105, -2, 100, 100_000),
            ],
            vec![rule(9105, -2, 100, 100_000), rule(9101, -1, 100, 100_000)],
        ];
        // a fight not won gives nothing
        assert!(fight.items_won().is_empty());
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        let items = fight.items_won();
        assert_eq!(items, vec![(9101, 2), (9105, 1)], "the sure drops come, the job one and the ceil one do not");
        assert_eq!(items, fight.items_won(), "the same fight gives the same items");
        let ServerMessage::FightEnded { raw, .. } =
            fight.end_for(1, &[Ending { hero: 1, gain: Gain::default(), who: who(), items: items.clone() }])
        else {
            panic!("no GE")
        };
        let end = retro_protocol::fight::read_fight_end(&raw).expect("the end reads back");
        assert_eq!(retro_protocol::fight::read_items(&end.entries[0].items), items, "{raw}");
        assert!(raw.contains(";;;9101~2,9105~1;0|"), "{raw}");
        // a 0 % chance never comes, whatever the seed
        let mut never = fight.clone();
        never.drops = vec![vec![rule(9102, -1, 100, 0)]];
        assert!(never.items_won().is_empty());
    }

    #[test]
    fn the_ap_and_mp_of_the_worn_objects_are_the_ones_of_the_turn() {
        let worn = Hero {
            life: 50,
            max_life: 50,
            ap: 9,
            mp: 5,
            prospecting: 100,
            stats: FightStats::default(),
            line: HeroLine::default(),
        };
        let fight = Fight::new(&grid(), 1, 200, 150, worn, &members(), &cells()).unwrap();
        let me = fight.fighters.iter().find(|f| f.id == 1).unwrap();
        assert_eq!((me.max_ap, me.max_mp), (9, 5), "the turn starts with the sheet's AP and MP");
    }

    #[test]
    fn the_prospection_of_the_worn_objects_lets_a_higher_ceil_drop() {
        use crate::monsters::DropRule;
        // Invented item 9103 with a ceil of 150: out of reach of the base prospection (100), in reach with 160.
        let (_grid, mut fight) = started();
        fight.foes = vec![(3, crate::monsters::Reward::default())];
        fight.drops = vec![vec![DropRule { model: 9103, action: -1, ceil: 150, chance: 100_000 }]];
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        assert!(fight.items_won().is_empty(), "the base prospection is under the ceil");
        fight.prospects = vec![(1, 160)];
        assert_eq!(fight.items_won(), vec![(9103, 1)], "the worn objects add to the prospection");
    }

    #[test]
    fn a_lost_fight_gives_nothing_and_a_group_of_ratio_three_or_more_gives_less() {
        let reward = |xp, kamas_min, kamas_max| crate::monsters::Reward { xp, kamas_min, kamas_max };
        let (_grid, mut fight) = started();
        fight.foes = vec![(3, reward(200, 0, 0))];
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        let near = fight.gain(1, 1).xp;
        fight.foes = vec![(3, reward(200, 0, 0)), (30, reward(200, 0, 0))];
        assert!(fight.gain(1, 1).xp < near, "a far level in the group shares less");
        set_life(&mut fight, 1, 0);
        assert_eq!(fight.gain(1, 1), Gain::default());
    }

    #[test]
    fn a_life_steal_takes_the_damage_and_gives_the_caster_half_of_it() {
        // steal of 10 water: the monster loses 10, the character (missing 20 of 50) gets 5 back
        let table = SpellTable::parse("7:1:2:1:1:0:91,10,10\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 50);
        set_life(&mut fight, 1, 30);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert_eq!(life_of(&fight, MONSTER), 40);
        assert_eq!(life_of(&fight, 1), 35);
        // the damage is sent first, then the heal, as an action of the target (the game's order)
        let hit = game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 });
        let heal = game(Some(1), FightAction::Life { source: MONSTER, target: 1, delta: 5 });
        let at = out.iter().position(|m| *m == hit).expect("the damage is sent");
        assert_eq!(out[at + 1], heal);
    }

    #[test]
    fn a_poison_does_nothing_at_the_cast_and_takes_life_at_each_turn_of_the_holder() {
        // poison of 10 water for 2 turns: nothing at the cast, then 10 at each start of the monster's turn
        let table = SpellTable::parse("7:1:2:1:1:0:96,10,10,2,0,1d1+9\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 50);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert_eq!(life_of(&fight, MONSTER), 50, "no damage at the cast");
        assert!(!out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 })));
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs.len(), 1);
        fight.pass(1, &g, &table);
        assert_eq!(life_of(&fight, MONSTER), 40, "the first turn of the holder");
        fight.pass(1, &g, &table);
        assert_eq!(life_of(&fight, MONSTER), 30, "the second turn of the holder");
        // the poison has run its two turns: the third turn of the holder takes nothing more
        fight.pass(1, &g, &table);
        assert_eq!(life_of(&fight, MONSTER), 30);
        assert!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs.is_empty());
    }

    #[test]
    fn a_poison_that_kills_the_holder_ends_its_turn_before_it_plays() {
        let table = SpellTable::parse("7:1:2:1:1:0:96,10,10,2,0,1d1+9\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 6);
        fight.cast(1, &g, 7, c1, &table, &known);
        let out = fight.pass(1, &g, &table);
        assert_eq!(life_of(&fight, MONSTER), 0, "the poison takes the 6 life left");
        assert!(
            !out.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id, .. } if *id == MONSTER)),
            "a dead fighter does not play"
        );
    }

    #[test]
    fn a_heal_over_time_heals_at_each_turn_of_the_character_and_not_at_the_cast() {
        let table = SpellTable::parse("7:1:2:0:1:0:108,6,6,2,0,1d1+5\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        set_life(&mut fight, 1, 30);
        fight.cast(1, &g, 7, 200, &table, &known);
        assert_eq!(life_of(&fight, 1), 30, "nothing at the cast");
        fight.pass(1, &g, &table);
        assert_eq!(life_of(&fight, 1), 36, "healed at the start of the next turn");
    }

    #[test]
    fn the_gm_list_gives_every_fighter_its_plus_line_in_cell_order_and_a_joiner_is_in_it() {
        let g = grid();
        let mut foes = members();
        foes[0].2.look =
            Look { monster: 39, grade: 2, figure: 1044, size: 100, colors: ["ff0000".into(), "".into(), "".into()] };
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &foes, &cells()).unwrap();
        let line = HeroLine {
            name: "Brisa".into(),
            class: 3,
            figure: 31,
            size: 100,
            sex: 1,
            level: 12,
            colors: [None, None, None],
            life: 50,
            ..HeroLine::default()
        };
        let joiner = Hero { line: line.clone(), ..hero() };
        // a character who joins during the placement: it gets a cell of team 0 and its line in the list
        let before = fight.gm_packet().write();
        assert_eq!(before.matches('|').count(), 3, "the first character and the two monsters");
        let cell = fight.join_hero(2, joiner);
        assert!(cell.is_some(), "a free cell of team 0 is left");
        let text = fight.gm_packet().write();
        assert!(text.starts_with("GM|+"), "one GM, then the lines with `+`: {text}");
        let lines: Vec<&str> = text.trim_start_matches("GM|").split('|').collect();
        assert_eq!(lines.len(), 4, "two characters and two monsters: {text}");
        let cells: Vec<i32> =
            lines.iter().map(|l| l.split(';').next().unwrap().trim_start_matches('+').parse().unwrap()).collect();
        assert!(cells.windows(2).all(|w| w[0] <= w[1]), "in the order of the cells: {cells:?}");
        assert!(
            lines.iter().any(|l| l.contains(";1;0;1;Brisa;") || l.contains(";1;0;1;")),
            "the first character: {text}"
        );
        assert!(
            lines.iter().any(|l| l.starts_with(&format!("+{};1;0;2;Brisa;3;31^100;1;", cell.unwrap()))),
            "the joiner's line with its cell and its class and figure: {text}"
        );
        assert!(lines.iter().any(|l| l.contains(";1044^100;2;ff0000;;;0,0,0,0;")), "the monster's look: {text}");
        // a fighter with no life is not in the list
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().life = 0;
        assert_eq!(
            fight.gm_packet().write().matches('|').count(),
            3,
            "the dead monster leaves the list: three lines left"
        );
    }

    #[test]
    fn a_summon_sends_its_actor_line_and_the_new_turn_order() {
        let (_g, mut fight) = started();
        let mut sheet = members()[0].2.clone();
        sheet.look = Look {
            monster: 39,
            grade: 2,
            figure: 1044,
            size: 100,
            colors: ["ff0000".into(), "00ff00".into(), "0000ff".into()],
        };
        let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        let id = fight.summon(1, &sheet, free).expect("summoned");
        let body = format!(
            "+{free};1;0;{id};39;-2;1044^100;2;ff0000;00ff00;0000ff;0,0,0,0;{};{};{};0",
            sheet.life, sheet.ap, sheet.mp
        );
        let order: Vec<String> = fight.order.iter().map(i64::to_string).collect();
        let sent = fight.summon_messages(1, id, &sheet);
        assert_eq!(sent[0].write(), format!("GA;181;1;{body}"));
        assert_eq!(sent[1].write(), format!("GA;999;1;GTL|{}", order.join("|")));
        assert!(fight.summon_messages(1, id + 100, &sheet).is_empty(), "no such fighter, nothing sent");
    }

    #[test]
    fn a_summon_spell_adds_one_summon_on_a_free_cell_up_to_the_limit() {
        // effect 181: a monster of 39 or 40 at grade 1 or 2 (drawn), range 0 to 30, one AP
        let table = SpellTable::parse("9:1:1:0:30:0:181,39:40,1:2\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let sheet = members()[0].2.clone();
        let sheets: BTreeMap<(u32, u8), Sheet> = [((39, 1), sheet.clone()), ((40, 2), sheet)].into_iter().collect();
        let (g, fight) = started();
        let mut fight = fight.with_summon_sheets(sheets);
        let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        let out = fight.cast(1, &g, 9, free, &table, &known);
        assert!(out.iter().any(|m| m.write().starts_with("GA;181;1;+")), "{out:?}");
        let summons: Vec<&Fighter> = fight.fighters.iter().filter(|f| f.summoner == Some(1)).collect();
        assert_eq!(summons.len(), 1, "one summon");
        assert_eq!((summons[0].cell, summons[0].team), (free, 0));
        // the limit of the character is one summon alive: the second is not made
        let other = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        let out = fight.cast(1, &g, 9, other, &table, &known);
        assert!(!out.iter().any(|m| m.write().starts_with("GA;181")), "{out:?}");
        assert_eq!(fight.fighters.iter().filter(|f| f.summoner == Some(1)).count(), 1);
        // a cell with a fighter on it is refused
        let (g, fight) = started();
        let mut fight = fight.with_summon_sheets(BTreeMap::new());
        let out = fight.cast(1, &g, 9, 200, &table, &known);
        assert!(
            !out.iter().any(|m| m.write().starts_with("GA;181")),
            "no sheets and a taken cell, nothing summoned: {out:?}"
        );
    }

    #[test]
    fn a_critical_summon_spell_summons_only_on_a_critical_through_effect_181() {
        // the normal level has no summon; its critical level has effect 181 (spec 43, R7-B3)
        let table = SpellTable::parse("9:1:1:0:30:0:100,4,4\n")
            .unwrap()
            .with_criticals("9:1:1:0:0:0:-:-:181,39:40,1:2\n")
            .unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let sheet = members()[0].2.clone();
        let sheets: BTreeMap<(u32, u8), Sheet> = [((39, 1), sheet.clone()), ((40, 2), sheet)].into_iter().collect();
        let (mut criticals, mut normals) = (0, 0);
        let (g, fight) = started();
        let mut fight = fight.with_summon_sheets(sheets);
        for _ in 0..40 {
            // one fight, the summon taken off after each cast, so that each cast draws its own seed
            fight.fighters.retain(|f| f.summoner != Some(1));
            fight.order.retain(|id| fight.fighters.iter().any(|f| f.id == *id));
            fight.fighters[0].ap = 6;
            let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
            let out = fight.cast(1, &g, 9, free, &table, &known);
            let critical = out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. }));
            let summoned = out.iter().any(|m| m.write().starts_with("GA;181;1;+"));
            assert_eq!(summoned, critical, "a summon only on a critical: {out:?}");
            if critical {
                criticals += 1;
                let pos = |kind: i32| {
                    out.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: k, .. } if *k == kind))
                };
                assert!(pos(300) < pos(301) && pos(301) < out.iter().position(|m| m.write().starts_with("GA;181;")));
            } else {
                normals += 1;
            }
        }
        assert!(criticals > 0 && normals > 0, "{criticals} criticals and {normals} normal casts of 40");
    }

    #[test]
    fn a_summon_takes_the_turn_after_its_summoner_on_a_free_cell_and_a_taken_cell_is_refused() {
        let (_g, mut fight) = started();
        let sheet = members()[0].2.clone();
        let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        assert_eq!(fight.summon(1, &sheet, 200), None, "the character's own cell is taken");
        let id = fight.summon(1, &sheet, free).expect("summoned");
        assert!(id < FIRST_MONSTER_ID, "its id is below the monsters' ids");
        assert_eq!(fight.order[1], id, "right after its summoner");
        assert_eq!(fight.fighters.iter().find(|f| f.id == id).map(|f| (f.team, f.summoner)), Some((0, Some(1))));
    }

    #[test]
    fn a_summon_plays_like_a_monster_against_the_other_team() {
        // the summon is next to the monster: it hits it with its spell for 5 at its turn, the character does not move
        let table = SpellTable::parse("7:1:3:1:1:0:100,5,5\n").unwrap().with_types("7:0\n").unwrap();
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 50);
        let s = cells().into_iter().find(|&c| c != 200 && c != c1 && (g.distance(c, c1) == 1)).unwrap();
        let mut sheet = members()[0].2.clone();
        sheet.spells = vec![(7, 1)];
        sheet.ap = 3; // the AP of one spell: a repeat would cast again (spec 44 §29)
        let id = fight.summon(1, &sheet, s).unwrap();
        let out = fight.pass(1, &g, &table);
        assert_eq!(life_of(&fight, MONSTER), 45);
        assert!(
            out.iter().any(|m| matches!(m, ServerMessage::ActionStarted(a) if *a == id)),
            "the summon plays its turn"
        );
    }

    #[test]
    fn a_summon_dies_with_its_summoner() {
        let (_, mut fight) = started();
        let sheet = members()[0].2.clone();
        let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        let id = fight.summon(1, &sheet, free).unwrap();
        set_life(&mut fight, 1, 3);
        hit_of(&mut fight, MONSTER, 1, 96, 50);
        assert_eq!(life_of(&fight, 1), 0);
        assert_eq!(life_of(&fight, id), 0, "the summon dies with its summoner");
        assert_eq!(fight.outcome(), Some(1), "the fight is lost");
    }

    #[test]
    fn a_clone_sends_its_actor_line_and_the_new_turn_order() {
        let (_g, mut fight) = started();
        let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        fight.hero_lines.insert(
            1,
            HeroLine {
                name: "Brisa".into(),
                class: 3,
                figure: 31,
                size: 100,
                level: 12,
                life: 40,
                ..HeroLine::default()
            },
        );
        let id = fight.clone_hero(1, free).expect("cloned");
        let sent = fight.clone_messages(1, id);
        assert_eq!(sent.len(), 2);
        let text = sent[0].write();
        assert!(text.starts_with("GA;180;1;+"), "{text}");
        assert!(text.contains(&format!("+{free};1;0;{id};Brisa;3;31^100;")), "{text}");
        assert!(sent[1].write().starts_with("GA;999;1;GTL|"));
        assert!(fight.clone_messages(1, 1).is_empty(), "a character is not a clone");
        assert!(fight.clone_messages(1, id + 100).is_empty(), "no such clone");
    }

    #[test]
    fn a_clone_of_a_character_is_made_after_it_with_its_full_numbers_and_no_spell() {
        // effect 180 (spec 43 R7-J2): the clone copies the character, right after it in the order
        let (_g, mut fight) = started();
        let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        set_life(&mut fight, 1, 4);
        let id = fight.clone_hero(1, free).expect("cloned");
        let me = fight.fighters.iter().find(|f| f.id == 1).unwrap().clone();
        let clone = fight.fighters.iter().find(|f| f.id == id).unwrap();
        assert_eq!((clone.life, clone.max_life), (me.max_life, me.max_life), "full life");
        assert_eq!((clone.ap, clone.mp), (me.max_ap, me.max_mp));
        assert_eq!((clone.cell, clone.team, clone.summoner), (free, 0, Some(1)));
        assert!(clone.clone && clone.spells.is_empty() && clone.ia == 0);
        assert_eq!(clone.stats, me.stats, "the clone takes the characteristics of its character");
        let at = fight.order.iter().position(|&o| o == 1).unwrap();
        assert_eq!(fight.order.get(at + 1), Some(&id), "right after the character");
    }

    /// A clone of the character on a free cell three steps from the monster, with the monster as its nearest foe.
    fn clone_three_steps_from_the_monster(g: &Grid, fight: &mut Fight) -> (i64, i32) {
        let mon = fight.cell_of(MONSTER);
        let free = cells()
            .into_iter()
            .find(|&c| g.distance(c, mon) == 3 && fight.fighters.iter().all(|f| f.cell != c))
            .unwrap();
        let id = fight.clone_hero(1, free).expect("cloned");
        (id, free)
    }

    #[test]
    fn a_clone_walks_next_to_its_nearest_foe_and_never_casts() {
        // spec 44 §81: the Blocker walks to the foe and stops next to it; a clone has no spell to cast
        let (g, mut fight) = started();
        let table = ia_1_table();
        let (clone, _) = clone_three_steps_from_the_monster(&g, &mut fight);
        fight.fighters.iter_mut().find(|f| f.id == clone).unwrap().ia = 1;
        let out = fight.pass(1, &g, &table);
        let mon = fight.cell_of(MONSTER);
        let me = fight.fighters.iter().find(|f| f.id == clone).unwrap();
        assert_eq!(g.distance(me.cell, mon), 1, "it walked next to the monster");
        assert_eq!(me.ap, me.max_ap, "no AP spent: it cast nothing");
        assert!(!format!("{out:?}").contains("kind: 300"), "no cast of the clone");
        assert!(out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(id) if *id == clone)), "its turn ends");
    }

    #[test]
    fn a_clone_with_no_move_points_stays_where_it_is_and_its_turn_ends() {
        // spec 44 §81: no walk to the foe and no walk round it: the count runs out and nothing moves
        let (g, mut fight) = started();
        let table = ia_1_table();
        let (clone, free) = clone_three_steps_from_the_monster(&g, &mut fight);
        // the move points come back to the maximum at the turn start, so the maximum is the one at zero
        let me = fight.fighters.iter_mut().find(|f| f.id == clone).unwrap();
        (me.mp, me.max_mp) = (0, 0);
        let out = fight.pass(1, &g, &table);
        assert_eq!(fight.cell_of(clone), free, "no move point, no walk");
        assert!(out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(id) if *id == clone)), "its turn ends");
    }

    #[test]
    fn a_clone_is_refused_for_a_monster_a_taken_cell_or_an_unknown_caster() {
        let (_g, mut fight) = started();
        let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        assert_eq!(fight.clone_hero(MONSTER, free), None, "only a character clones");
        assert_eq!(fight.clone_hero(1, 200), None, "the cell of the character is taken");
        assert_eq!(fight.clone_hero(777, free), None, "no such caster");
        assert!(fight.fighters.iter().all(|f| !f.clone), "nothing was made");
    }

    #[test]
    fn casting_effect_180_on_a_character_makes_its_clone_and_sends_both_messages() {
        // the real cast path (spec 43 R8-O3): spell 7 with effect 180 at level 1, cast by the character on an empty cell
        let (g, mut fight) = started();
        let me = fight.cell_of(1);
        let target = along(&g, me, 1, 2);
        fight.hero_lines.insert(
            1,
            HeroLine {
                name: "Brisa".into(),
                class: 3,
                figure: 31,
                size: 100,
                level: 12,
                life: 40,
                ..HeroLine::default()
            },
        );
        let table = SpellTable::parse("7:1:0:1:3:0:180,1,1\n").unwrap();
        let out = fight.cast(1, &g, 7, target, &table, &[Starting { spell: 7, level: 1, place: 1 }]);
        let clone = fight.fighters.iter().find(|f| f.clone).expect("a clone was made");
        assert_eq!((clone.cell, clone.summoner), (target, Some(1)));
        let texts: Vec<String> = out.iter().map(|m| m.write()).collect();
        assert!(texts.iter().any(|t| t.starts_with(&format!("GA;180;1;+{target};"))), "{texts:?}");
        assert!(texts.iter().any(|t| t.starts_with("GA;999;1;GTL|")), "{texts:?}");
    }

    #[test]
    fn a_clone_does_not_count_in_the_limit_of_effect_181() {
        // the character may have one summon of 181; its clone does not take that place (no at 180).
        // The effect is given directly, so that the roll of a spell does not decide the test.
        let effect = Effect {
            id: 181,
            min: 39,
            max: 1,
            min_list: vec![39],
            max_list: vec![1],
            third: 0,
            turns: 0,
            chance: 0,
            dice: None,
        };
        let sheet = members()[0].2.clone();
        let sheets: BTreeMap<(u32, u8), Sheet> = [((39, 1), sheet.clone())].into_iter().collect();
        let (_g, fight) = started();
        let mut fight = fight.with_summon_sheets(sheets);
        let first = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        fight.clone_hero(1, first).expect("cloned");
        let other = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        let out = fight.summon_effect(1, &effect, other, 7);
        assert!(out.iter().any(|m| m.write().starts_with("GA;181;1;+")), "the 181 summon is still allowed: {out:?}");
        assert_eq!(fight.fighters.iter().filter(|f| f.summoner == Some(1) && !f.clone).count(), 1);
        // and the limit of one still holds for summons, the clone aside
        let out = fight.summon_effect(
            1,
            &effect,
            cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap(),
            9,
        );
        assert!(out.is_empty(), "the second summon is refused: {out:?}");
    }

    #[test]
    fn a_clone_dies_with_its_character() {
        let (_g, mut fight) = started();
        let free = cells().into_iter().find(|&c| fight.fighters.iter().all(|f| f.cell != c)).unwrap();
        let id = fight.clone_hero(1, free).unwrap();
        set_life(&mut fight, 1, 3);
        hit_of(&mut fight, MONSTER, 1, 96, 50);
        assert_eq!(life_of(&fight, id), 0, "the clone dies with its character");
        assert_eq!(fight.outcome(), Some(1), "the fight is lost; the clone does not decide it");
    }

    #[test]
    fn direct_damage_is_cut_at_the_life_the_target_had() {
        let table = SpellTable::parse("7:1:2:1:1:0:99,40,40\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 7);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert_eq!(life_of(&fight, MONSTER), 0, "never below 0");
        assert!(out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -7 })));
    }

    #[test]
    fn a_life_steal_is_cut_at_the_life_the_target_had_and_heals_no_more_than_the_missing_life() {
        let table = SpellTable::parse("7:1:2:1:1:0:95,10,10\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        // the monster has 3 life: the damage shown is 3 and the character heals half of that
        set_life(&mut fight, MONSTER, 3);
        set_life(&mut fight, 1, 49);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert!(out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -3 })));
        assert!(out.contains(&game(Some(1), FightAction::Life { source: MONSTER, target: 1, delta: 1 })));
        assert_eq!(life_of(&fight, 1), 50);

        // a fresh fight: the character misses 1 life, so a steal of 10 with the monster at 50 heals only that 1
        let (g, mut fight) = started();
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 50);
        set_life(&mut fight, 1, 49);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert!(out
            .iter()
            .any(|m| matches!(m, ServerMessage::GameAction { kind: 100, fields, .. } if fields[1] == "1,+1")));
        assert_eq!(life_of(&fight, 1), 50);
        assert_eq!(life_of(&fight, MONSTER), 40);
    }

    #[test]
    fn a_heal_gives_an_ally_or_the_character_life_up_to_its_maximum() {
        // heal of 6 at a distance of 0 (the character's own cell), no intelligence: 6 life
        let table = SpellTable::parse("7:1:2:0:1:0:108,6,6\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        set_life(&mut fight, 1, 30);
        let out = fight.cast(1, &g, 7, 200, &table, &known);
        assert_eq!(life_of(&fight, 1), 36);
        assert!(out.contains(&game(Some(1), FightAction::Heal { source: 1, target: 1, amount: 6 })));
        // a fresh fight with 2 missing: the heal is cut at the maximum
        let (g, mut fight) = started();
        set_life(&mut fight, 1, 48);
        let out = fight.cast(1, &g, 7, 200, &table, &known);
        assert_eq!(life_of(&fight, 1), 50);
        assert!(out.contains(&game(Some(1), FightAction::Heal { source: 1, target: 1, amount: 2 })));
        // a heal aimed at an ally (target 4) on a cell with a monster: the monster is not healed, the cast still goes
        let allies = table.clone().with_targets("7:1:-:4\n").unwrap();
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 20);
        let out = fight.cast(1, &g, 7, c1, &allies, &known);
        assert_ne!(out, refused());
        assert_eq!(life_of(&fight, MONSTER), 20);
    }

    #[test]
    fn a_critical_rate_of_one_is_raised_to_two_on_a_cast() {
        // the game's spell path has no test below 2 before the bonus; the raise to 2 gives half of the casts
        let (g, mut fight) = started();
        let c1 = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, c1);
        let table =
            SpellTable::parse("7:1:3:1:3:0:100,4,4\n").unwrap().with_criticals("7:1:1:0:0:0:-:-:100,10,10\n").unwrap();
        let mut criticals = 0;
        for _ in 0..200 {
            fight.fighters[0].ap = 6;
            set_life(&mut fight, MONSTER, 50_000);
            let out = cast_7(&mut fight, &g, &table, c1);
            criticals += out.iter().filter(|m| matches!(m, ServerMessage::GameAction { kind: 301, .. })).count();
        }
        assert!((60..=140).contains(&criticals), "{criticals} criticals of 200 casts at rate 1 (raised to 2)");
    }

    #[test]
    fn the_target_dodge_with_wisdom_lowers_the_points_taken() {
        // the target's AP dodge is 0 in its sheet and 40 of wisdom (10 of dodge through): the chance to
        // lose a point is 5 percent, not the 50 of a raw dodge of 0 (`points_lost` reads both dodges with)
        let (_g, mut fight) = started();
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().stats.add(124, 40);
        let taken = (0..2000u64).filter(|s| fight.points_taken(1, MONSTER, 3, false, *s) > 0).count();
        assert!(taken < 400, "{taken} of 2000 casts take a point with 10 of dodge (about 14 percent)");
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().stats.add(124, -40);
        let plain = (0..2000u64).filter(|s| fight.points_taken(1, MONSTER, 3, false, *s) > 0).count();
        assert!(plain > 1500, "{plain} of 2000 casts take a point with no dodge (about 87 percent)");
    }

    #[test]
    fn the_points_lost_are_not_capped_at_the_points_left_this_turn() {
        // 1 AP left of a total of 6 and a removal of 3 with equal dodges: the game's draw can take 2 or 3 points
        let (_g, mut fight) = started();
        let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        (m.max_ap, m.ap) = (6, 1);
        let lost: Vec<i64> = (0..200u64).map(|s| fight.points_taken(1, MONSTER, 3, false, s)).collect();
        assert!(lost.iter().all(|&l| (0..=3).contains(&l)));
        assert!(lost.iter().any(|&l| l >= 2), "no draw takes more than 1 of the 1 AP left");
    }

    #[test]
    fn the_chance_to_lose_a_point_uses_the_total_points_not_the_ones_left() {
        // the target has its full total of 6 AP and MP but 1 left this turn: the game reads and
        // (base plus buffs), so a point is lost about half the time with equal dodges (`pts / max` is 1)
        for mp in [false, true] {
            let (_g, mut fight) = started();
            let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
            (m.max_ap, m.max_mp, m.ap, m.mp) = (6, 6, 1, 1);
            let taken = (0..2000u64).filter(|s| fight.points_taken(1, MONSTER, 1, mp, *s) > 0).count();
            assert!(
                taken > 700,
                "{taken} of 2000 casts take a point from 1 left of a total of 6 (about 1000 expected)"
            );
        }
    }

    #[test]
    fn a_damage_and_a_heal_in_one_cast_hit_the_enemy_and_heal_the_caster() {
        // damage 4 on the enemy (target 1, enemies) and heal 6 on the caster (target 32, the caster); both one cell
        let table = SpellTable::parse("7:1:2:1:1:0:96,4,4|108,6,6\n").unwrap().with_targets("7:1:-:1,32\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        set_life(&mut fight, 1, 30);
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 7, c1, &table, &known);
        assert!(life_of(&fight, MONSTER) < 50, "the enemy is hit");
        assert_eq!(life_of(&fight, 1), 36, "the caster is healed in the same cast");
    }

    #[test]
    fn an_area_effect_hits_every_enemy_of_its_zone() {
        // a hit of 4 on a circle of radius 1 around the cell of the first monster (target 1, enemies only)
        let table = SpellTable::parse("7:1:2:1:2:0:96,4,4\n").unwrap().with_targets("7:1:Cb:1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let second = [1u8, 3, 5, 7]
            .into_iter()
            .map(|d| step(&g, c1, d))
            .find(|&c| c != 200 && c != c1 && g.cell(c).is_some())
            .unwrap();
        set_cell(&mut fight, MONSTER - 1, second);
        fight.cast(1, &g, 7, c1, &table, &known);
        assert!(
            life_of(&fight, MONSTER) < 50 && life_of(&fight, MONSTER - 1) < 60,
            "both monsters of the zone are hit"
        );
        assert_eq!(life_of(&fight, 1), 50, "the caster is not an enemy of itself");
    }

    #[test]
    fn target_zero_hits_an_ally_standing_in_the_area() {
        // a hit of 4 on a circle of radius 1 around a cell two steps from the caster, with no target number: the
        // summon of the caster (an ally) and the monster in the zone are both hit
        let table = SpellTable::parse("7:1:2:1:2:0:96,4,4\n").unwrap().with_targets("7:1:Cb:0\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let target = step(&g, next_to(&g, 200), 1);
        let around: Vec<i32> = [1u8, 3, 5, 7]
            .into_iter()
            .map(|d| step(&g, target, d))
            .filter(|&c| c != 200 && g.cell(c).is_some())
            .collect();
        let (ally_cell, enemy_cell) = (around[0], around[1]);
        set_cell(&mut fight, MONSTER, enemy_cell);
        let sheet = members()[0].2.clone();
        let summon = fight.summon(1, &sheet, ally_cell).unwrap();
        fight.cast(1, &g, 7, target, &table, &known);
        assert!(life_of(&fight, summon) < 50, "the ally in the area is hit");
        assert!(life_of(&fight, MONSTER) < 50, "and so is the enemy");
    }

    /// The AP the fighter `id` has (the test reads it from the fight).
    fn ap_of(fight: &Fight, id: i64) -> i64 {
        fight.fighters.iter().find(|f| f.id == id).unwrap().ap
    }

    fn mp_of(fight: &Fight, id: i64) -> i64 {
        fight.fighters.iter().find(|f| f.id == id).unwrap().mp
    }

    #[test]
    fn an_ap_steal_gives_the_target_a_buff_of_the_points_and_the_caster_its_points_now() {
        // the game: the target's loss is a buff of 101 (it leaves at the target's next turn), the caster gets the
        // points at once (it is its turn) and a buff of 111 with 0 turns stored as 1
        let table = SpellTable::parse("7:1:2:1:1:0:84,3,3\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        let lost = mp_buffs_effect(&fight, MONSTER, 101).map_or(0, |b| b.1);
        assert!((0..=3).contains(&lost), "the spell takes at most its 3 points");
        assert_eq!(ap_of(&fight, MONSTER), 6, "the target keeps its AP until its next turn");
        assert_eq!(ap_of(&fight, 1), 6 - 2 + lost);
        if lost > 0 {
            assert!(out.contains(&ServerMessage::FightBuff(BuffPacket {
                effect: 101,
                target: MONSTER,
                fields: vec![lost.to_string(), "".into(), "".into(), "".into()],
                duration: 1,
                spell: 7,
            })));
            let loss = game(
                Some(1),
                FightAction::Points { kind: 101, actor: 1, target: MONSTER, delta: -lost, turns: Some(0) },
            );
            let gain = game(Some(1), FightAction::Buff { effect: 111, caster: 1, target: 1, value: lost, turns: 1 });
            assert!(out.contains(&loss) && out.contains(&gain));
        }
    }

    #[test]
    fn a_target_with_no_ap_loses_none_and_the_spell_says_what_was_dodged() {
        let table = SpellTable::parse("7:1:2:1:1:0:84,3,3\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().ap = 0;
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert_eq!(ap_of(&fight, MONSTER), 0);
        assert_eq!(ap_of(&fight, 1), 6 - 2);
        assert!(out.contains(&game(Some(1), FightAction::Dodged { kind: 308, actor: 1, target: MONSTER, points: 3 })));
    }

    #[test]
    fn an_mp_steal_gives_the_target_a_buff_of_127_and_the_caster_a_buff_of_128_with_the_spell_turns() {
        let table = SpellTable::parse("7:1:2:1:1:0:77,2,2\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        let lost = mp_buffs_effect(&fight, MONSTER, 127).map_or(0, |b| b.1);
        assert!((0..=2).contains(&lost));
        assert_eq!(mp_of(&fight, MONSTER), 3, "the target keeps its MP until its next turn");
        assert_eq!(mp_of(&fight, 1), 3 + lost);
        assert_eq!(ap_of(&fight, 1), 6 - 2, "an MP steal costs AP only once");
        if lost > 0 {
            let loss = game(
                Some(1),
                FightAction::Points { kind: 127, actor: 1, target: MONSTER, delta: -lost, turns: Some(0) },
            );
            let gain = game(Some(1), FightAction::Buff { effect: 128, caster: 1, target: 1, value: lost, turns: 1 });
            assert!(out.contains(&loss) && out.contains(&gain));
        }
    }

    #[test]
    fn a_steal_that_takes_points_writes_the_game_messages_for_both_fighters() {
        let (_g, mut fight) = started();
        for mp in [false, true] {
            let seed =
                (0..500u64).find(|s| fight.points_taken(1, MONSTER, 3, mp, *s) > 0).expect("a seed that takes points");
            let lost = fight.points_taken(1, MONSTER, 3, mp, seed);
            let (loss_kind, gain_kind) = if mp { (127, 128) } else { (101, 111) };
            let before_caster = if mp { mp_of(&fight, 1) } else { ap_of(&fight, 1) };
            let before_target = if mp { mp_of(&fight, MONSTER) } else { ap_of(&fight, MONSTER) };
            let out = fight.steal_points(1, MONSTER, 3, seed, 1, mp, 2, 7);
            assert_eq!(
                if mp { mp_of(&fight, MONSTER) } else { ap_of(&fight, MONSTER) },
                before_target,
                "no points leave the target now"
            );
            // the spell 7 is one of the spells of the list 1, 4, 5, 6, 7, 14, 18, 20: cast on someone else, the buff
            // gets one turn more when stored, and the GIE announces one turn less
            assert!(mp_buffs_effect(&fight, MONSTER, loss_kind).is_some_and(|b| b.1 == lost && b.2 == 3));
            assert!(out.contains(&ServerMessage::FightBuff(BuffPacket {
                effect: loss_kind as i32,
                target: MONSTER,
                fields: vec![lost.to_string(), "".into(), "".into(), "".into()],
                duration: 2,
                spell: 7,
            })));
            assert!(out.contains(&game(
                Some(1),
                FightAction::Points { kind: loss_kind as i32, actor: 1, target: MONSTER, delta: -lost, turns: Some(2) },
            )));
            // the caster's buff stores the spell's turns (2) plus one for itself on an MP steal, and 0 plus one on an AP steal
            let stored = if mp { 3 } else { 1 };
            assert!(out.contains(&game(
                Some(1),
                FightAction::Buff { effect: gain_kind, caster: 1, target: 1, value: lost, turns: stored },
            )));
            if fight.is_active(1) {
                let after = if mp { mp_of(&fight, 1) } else { ap_of(&fight, 1) };
                assert_eq!(after, before_caster + lost, "the caster gets its points now when it is its turn");
            }
        }
    }

    /// The (effect, value, turns) of the first buff of `effect` on fighter `id`.
    fn mp_buffs_effect(fight: &Fight, id: i64, effect: u32) -> Option<(u32, i64, i32)> {
        mp_buffs(fight, id).into_iter().find(|b| b.0 == effect)
    }

    fn mp_buffs(fight: &Fight, id: i64) -> Vec<(u32, i64, i32)> {
        let f = fight.fighters.iter().find(|f| f.id == id).unwrap();
        f.buffs.iter().map(|b| (b.effect, b.value, b.turns)).collect()
    }

    #[test]
    fn an_mp_removal_of_one_turn_is_a_buff_announced_but_read_from_the_next_turn() {
        let table = SpellTable::parse("7:1:2:1:1:0:127,2,2,1,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        let buffs = mp_buffs(&fight, MONSTER);
        let taken = buffs.first().map_or(0, |b| b.1);
        assert!((0..=2).contains(&taken));
        assert_eq!(mp_of(&fight, MONSTER), 3, "the MP of the game is not taken at once by 127");
        if taken > 0 {
            assert_eq!(buffs, vec![(127, taken, 1)]);
            assert_eq!(fight.buff_points(MONSTER, true), -taken);
            let loss = game(
                Some(1),
                FightAction::Points { kind: 127, actor: MONSTER, target: MONSTER, delta: -taken, turns: None },
            );
            assert!(out.contains(&loss));
        }
        assert_eq!(mp_of(&fight, 1), 3, "the character keeps its MP: a removal takes none from the caster");
        assert_eq!(ap_of(&fight, 1), 6 - 2);
        let dodged = 2 - taken;
        if dodged > 0 {
            assert!(out.contains(&game(
                Some(1),
                FightAction::Dodged { kind: 309, actor: 1, target: MONSTER, points: dodged }
            )));
        }
    }

    #[test]
    fn an_mp_removal_of_more_turns_is_a_buff_and_leaves_the_current_mp() {
        let table = SpellTable::parse("7:1:2:1:1:0:127,2,2,3,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        let buffs = mp_buffs(&fight, MONSTER);
        let lost = buffs.first().map_or(0, |b| b.1);
        assert!((0..=2).contains(&lost));
        if lost > 0 {
            assert_eq!(buffs, vec![(127, lost, 3)]);
        }
        assert_eq!(mp_of(&fight, MONSTER), 3, "a buff of 3 turns takes nothing from the current MP now");
        assert!(!out.contains(&game(
            Some(1),
            FightAction::Points { kind: 127, actor: MONSTER, target: MONSTER, delta: -lost, turns: None }
        )));
    }

    #[test]
    fn an_ap_removal_takes_points_from_the_target_only_and_the_character_keeps_its_ap() {
        let table = SpellTable::parse("7:1:2:1:1:0:101,2,2\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        let buffs = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs.clone();
        let lost = buffs.first().map_or(0, |b| b.value);
        assert!((0..=2).contains(&lost));
        assert_eq!(ap_of(&fight, MONSTER), 6, "the fighter whose turn it is not stays: the loss is its buff");
        assert_eq!(ap_of(&fight, 1), 6 - 2);
        if lost > 0 {
            assert_eq!(buffs[0].effect, 101);
            assert_eq!(buffs[0].turns, -1, "a 0-turn loss of a monster lasts the fight (the game)");
            assert!(out.contains(&game(
                Some(1),
                FightAction::Points { kind: 101, actor: MONSTER, target: MONSTER, delta: -lost, turns: None }
            )));
        }
    }

    #[test]
    fn an_mp_gain_on_oneself_is_a_buff_and_raises_the_mp_of_the_turn_at_once() {
        let table = SpellTable::parse("7:1:2:0:0:0:128,2,2,3,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let out = fight.cast(1, &g, 7, 200, &table, &known);
        assert_eq!(mp_of(&fight, 1), 3 + 2);
        assert_eq!(mp_buffs(&fight, 1), vec![(128, 2, 4)], "3 turns, one more for the caster's own buff");
        assert!(out.contains(&game(
            Some(1),
            FightAction::Points { kind: 128, actor: 1, target: 1, delta: 2, turns: Some(4) }
        )));
    }

    #[test]
    fn an_mp_gain_on_an_ally_is_only_a_buff_and_does_not_raise_its_mp_at_once() {
        // spec 44 §67: the game raises the MP of the turn only when the target is the caster
        let (_g, mut fight) = started();
        let before = mp_of(&fight, MONSTER);
        fight.gain_mp(1, MONSTER, 2, 3, 7, 1);
        assert_eq!(mp_of(&fight, MONSTER), before, "the ally's MP went up at once");
        assert!(mp_buffs(&fight, MONSTER).iter().any(|b| b.0 == 128 && b.1 == 2), "the ally got no MP buff");
    }

    #[test]
    fn the_buffs_of_the_points_add_to_the_sheet_at_the_turn_start() {
        let (_g, mut fight) = started();
        fight.add_buff(MONSTER, 1, 127, 2, 2, 900);
        fight.add_buff(MONSTER, 1, 101, 1, 2, 900);
        fight.add_buff(MONSTER, 1, 128, 1, 2, 900);
        assert_eq!(fight.buff_points(MONSTER, true), 1 - 2);
        assert_eq!(fight.buff_points(MONSTER, false), -1);
        assert_eq!(fight.buff_points(1, false), 0, "a fighter with no buffs has its sheet points");
    }

    /// The cell next to `from` in the direction `d` of the fight grid (the test grid has no walls).
    fn step(g: &Grid, from: i32, d: u8) -> i32 {
        g.neighbor(from, d, true)
    }

    #[test]
    fn a_push_moves_the_target_one_cell_away_from_the_caster() {
        // the caster is on 200 and the monster on the cell next to it (direction 1): the push takes it one more cell
        let table = SpellTable::parse("7:1:2:1:1:0:5,1,1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let far = step(&g, c1, 1);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert_eq!(fight.cell_of(MONSTER), far);
        assert!(out.contains(&game(
            Some(1),
            FightAction::Displace { kind: 5, actor: MONSTER, target: MONSTER, cell: CellId(far as u16) }
        )));
    }

    #[test]
    fn a_push_into_a_fighter_or_a_wall_does_not_move_the_target_and_sends_nothing() {
        let table = SpellTable::parse("7:1:2:1:1:0:5,1,1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        // the other monster stands on the cell behind: nothing moves
        set_cell(&mut fight, MONSTER - 1, step(&g, c1, 1));
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert_eq!(fight.cell_of(MONSTER), c1);
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 5, .. })));
    }

    #[test]
    fn a_push_toward_a_cell_off_the_diagonal_lines_does_not_move_the_target() {
        // spec 44 §66: a push toward a cell off the caster's diagonal lines has no direction in the game
        let table = SpellTable::parse("7:1:2:1:2:0:5,1,1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let off = step(&g, step(&g, 200, 1), 3);
        set_cell(&mut fight, MONSTER, off);
        let out = fight.cast(1, &g, 7, off, &table, &known);
        assert_eq!(fight.cell_of(MONSTER), off, "an off-line target was pushed");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 5, .. })));
    }

    #[test]
    fn a_pull_moves_the_target_one_cell_towards_the_caster() {
        // the monster is two cells away (on the cell 2 steps from 200): the pull brings it next to the caster
        let table = SpellTable::parse("7:1:2:1:2:0:6,1,1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let near = next_to(&g, 200);
        let c2 = step(&g, near, 1);
        set_cell(&mut fight, MONSTER, c2);
        let out = fight.cast(1, &g, 7, c2, &table, &known);
        assert_eq!(fight.cell_of(MONSTER), near);
        assert!(out.contains(&game(
            Some(1),
            FightAction::Displace { kind: 5, actor: 1, target: MONSTER, cell: CellId(near as u16) }
        )));
    }

    /// Links `carrier` to `carried` as a carry (spec 47 §24) does: both states and the link, nothing sent.
    fn link_carry(fight: &mut Fight, carrier: i64, carried: i64) {
        let c = fight.fighters.iter_mut().find(|f| f.id == carrier).unwrap();
        c.carrying = Some(carried);
        c.states.insert(CARRIER_STATE, 1);
        let d = fight.fighters.iter_mut().find(|f| f.id == carried).unwrap();
        d.carried_by = Some(carrier);
        d.states.insert(CARRIED_STATE, 1);
    }

    #[test]
    fn a_pushed_carrier_sets_the_carried_one_down_on_the_cell_it_left_with_the_packets_in_order() {
        // the monster carries the second monster, both on the cell next to the caster; the push takes the carrier one cell
        let table = SpellTable::parse("7:1:2:1:1:0:5,1,1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_cell(&mut fight, MONSTER - 1, c1);
        link_carry(&mut fight, MONSTER, MONSTER - 1);
        let far = step(&g, c1, 1);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert_eq!(fight.cell_of(MONSTER), far, "the carrier moved");
        assert_eq!(fight.cell_of(MONSTER - 1), c1, "the carried one stays on the cell the carrier left");
        let displace =
            game(Some(1), FightAction::Displace { kind: 5, actor: MONSTER, target: MONSTER, cell: CellId(far as u16) });
        let carrier_off =
            game(Some(1), FightAction::State { caster: MONSTER, target: MONSTER, state: CARRIER_STATE, on: false });
        let carried_off = game(
            Some(1),
            FightAction::State { caster: MONSTER - 1, target: MONSTER - 1, state: CARRIED_STATE, on: false },
        );
        let throw =
            ServerMessage::GameAction { action: Some(1), kind: 51, fields: vec![MONSTER.to_string(), c1.to_string()] };
        let (a, b, c, d) = (
            position_in(&out, &displace),
            position_in(&out, &carrier_off),
            position_in(&out, &carried_off),
            position_in(&out, &throw),
        );
        assert!(a < b && b < c && c < d, "the order of the packets: {out:?}");
        assert!(fight.fighters.iter().all(|f| f.carrying.is_none() && f.carried_by.is_none()), "the link is cut");
        assert!(fight
            .fighters
            .iter()
            .all(|f| !f.states.contains_key(&CARRIER_STATE) && !f.states.contains_key(&CARRIED_STATE)));
    }

    #[test]
    fn a_pulled_carrier_sets_the_carried_one_down_on_the_cell_it_left() {
        // the monster and the one it carries stand two cells away; the pull brings the carrier next to the caster
        let table = SpellTable::parse("7:1:2:1:2:0:6,1,1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let near = next_to(&g, 200);
        let c2 = step(&g, near, 1);
        set_cell(&mut fight, MONSTER, c2);
        set_cell(&mut fight, MONSTER - 1, c2);
        link_carry(&mut fight, MONSTER, MONSTER - 1);
        let out = fight.cast(1, &g, 7, c2, &table, &known);
        assert_eq!(fight.cell_of(MONSTER), near);
        assert_eq!(fight.cell_of(MONSTER - 1), c2, "the carried one stays on the cell the carrier left");
        assert!(out.contains(&game(
            Some(1),
            FightAction::Displace { kind: 5, actor: 1, target: MONSTER, cell: CellId(near as u16) }
        )));
        assert!(out.contains(&ServerMessage::GameAction {
            action: Some(1),
            kind: 51,
            fields: vec![MONSTER.to_string(), c2.to_string()],
        }));
        assert!(fight.fighters.iter().all(|f| f.carrying.is_none() && f.carried_by.is_none()));
    }

    #[test]
    fn a_rooted_carrier_is_not_moved_and_keeps_the_one_it_carries() {
        let table = SpellTable::parse("7:1:2:1:1:0:5,1,1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_cell(&mut fight, MONSTER - 1, c1);
        link_carry(&mut fight, MONSTER, MONSTER - 1);
        root(&mut fight, MONSTER);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert_eq!(fight.cell_of(MONSTER), c1, "a rooted carrier was pushed");
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().carrying, Some(MONSTER - 1));
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 51, .. })));
    }

    /// Gives the fighter `id` the rooted state (6) with two turns, as a 950 put would (spec 47 §10).
    fn root(fight: &mut Fight, id: i64) {
        fight.fighters.iter_mut().find(|f| f.id == id).unwrap().states.insert(ROOTED_STATE, 2);
    }

    #[test]
    fn a_rooted_target_is_not_pushed_and_the_cast_still_costs_its_ap() {
        let table = SpellTable::parse("7:1:2:1:1:0:5,1,1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        root(&mut fight, MONSTER);
        let ap = ap_of(&fight, 1);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert!(ap_of(&fight, 1) < ap, "the cast was refused");
        assert_eq!(fight.cell_of(MONSTER), c1, "a rooted target was pushed");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 5, .. })));
    }

    #[test]
    fn a_rooted_target_is_not_pulled_and_sends_nothing() {
        let table = SpellTable::parse("7:1:2:1:2:0:6,1,1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let near = next_to(&g, 200);
        let c2 = step(&g, near, 1);
        set_cell(&mut fight, MONSTER, c2);
        root(&mut fight, MONSTER);
        let out = fight.cast(1, &g, 7, c2, &table, &known);
        assert_eq!(fight.cell_of(MONSTER), c2, "a rooted target was pulled");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 5, .. })));
    }

    #[test]
    fn a_joiner_gets_the_states_of_every_fighter_monsters_first() {
        let (_g, mut fight) = started();
        assert!(fight.resent_states().is_empty(), "no state, no packet");
        root(&mut fight, MONSTER);
        fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().states.insert(8, 1);
        let sent = fight.resent_states();
        assert_eq!(
            sent,
            vec![
                game(Some(7), FightAction::State { caster: MONSTER, target: MONSTER, state: 6, on: true }),
                game(Some(7), FightAction::State { caster: 1, target: 1, state: 8, on: true }),
            ]
        );
    }

    #[test]
    fn a_teleport_moves_the_caster_to_the_cell_and_a_mix_with_a_hit_is_not_refused() {
        let table = SpellTable::parse("7:1:2:1:3:0:4,1,1\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let near = next_to(&g, 200);
        let c2 = step(&g, near, 1);
        // a teleport needs no fighter on the cell: it goes to the empty cell 2 steps away
        let out = fight.cast(1, &g, 7, c2, &table, &known);
        assert_eq!(fight.cell_of(1), c2);
        assert_eq!(ap_of(&fight, 1), 6 - 2);
        assert!(out
            .contains(&game(Some(1), FightAction::Displace { kind: 4, actor: 1, target: 1, cell: CellId(c2 as u16) })));

        // a teleport mixed with a hit is not refused (the game has no such rule): the caster moves, the hit lands on
        // the cell (target 0: nobody there, so nothing is hit)
        let mixed = SpellTable::parse("7:1:2:1:3:0:4,1,1|96,1,1\n").unwrap();
        let (g, mut fight) = started();
        assert_ne!(fight.cast(1, &g, 7, c2, &mixed, &known), refused());
        assert_eq!(fight.cell_of(1), c2);
    }

    #[test]
    fn a_buff_on_oneself_is_announced_with_one_more_turn_and_raises_the_damage() {
        // spell 8: intelligence +40 for 3 turns on the caster's own cell; spell 9: fire 10 on an enemy
        let table = SpellTable::parse("8:1:2:0:0:0:126,40,40,3,0,0d0+40\n9:1:2:1:1:0:99,10,10\n").unwrap();
        let known = [Starting { spell: 8, level: 1, place: 1 }, Starting { spell: 9, level: 1, place: 2 }];
        let (g, mut fight) = started();
        let out = fight.cast(1, &g, 8, 200, &table, &known);
        let buff = FightAction::Buff { effect: 126, caster: 1, target: 1, value: 40, turns: 4 };
        assert!(out.contains(&game(Some(1), buff)), "{out:?}");
        assert_eq!(fight.total_stats(1).effect(formulas::id::INTELLIGENCE), 40);
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 40);
        fight.cast(1, &g, 9, c1, &table, &known);
        assert_eq!(life_of(&fight, MONSTER), 26, "10 * 1.4 = 14");
    }

    #[test]
    fn a_buff_spell_takes_any_living_fighter_on_its_cell() {
        let table = SpellTable::parse("8:1:2:1:1:0:157,10,10,2,0,0d0+10\n").unwrap();
        let known = [Starting { spell: 8, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 8, c1, &table, &known);
        // a loss of strength on a monster: no extra turn (not cast on oneself)
        let buff = FightAction::Buff { effect: 157, caster: 1, target: MONSTER, value: 10, turns: 2 };
        assert!(out.contains(&game(Some(1), buff)));
        assert_eq!(fight.total_stats(MONSTER).effect(formulas::id::STRENGTH), -10);
    }

    #[test]
    fn a_cast_records_its_target_and_its_wait() {
        let (_, mut fight) = started();
        fight.record_launch(1, 7, Some(MONSTER), 2);
        fight.record_launch(1, 7, None, 0);
        assert_eq!(
            fight.launches(1, 7),
            vec![
                Launch { spell: 7, target: Some(MONSTER), cooldown: 2 },
                Launch { spell: 7, target: None, cooldown: 0 },
            ]
        );
        assert!(fight.launches(1, 8).is_empty() && fight.launches(MONSTER, 7).is_empty());
        assert!(fight.on_cooldown(1, 7) && !fight.on_cooldown(1, 8));
    }

    #[test]
    fn a_wait_of_two_blocks_the_next_turn_and_goes_at_the_end_of_it() {
        let (_, mut fight) = started();
        fight.record_launch(1, 7, Some(MONSTER), 2);
        fight.end_turn_buffs(1);
        assert_eq!(fight.launches(1, 7)[0].cooldown, 1);
        assert!(fight.on_cooldown(1, 7), "still waiting at the caster's next turn");
        fight.end_turn_buffs(1);
        assert!(fight.launches(1, 7).is_empty() && !fight.on_cooldown(1, 7));
    }

    #[test]
    fn a_wait_of_zero_is_forgotten_at_the_end_of_the_casters_turn() {
        let (_, mut fight) = started();
        fight.record_launch(1, 7, None, 0);
        assert!(!fight.on_cooldown(1, 7), "no wait, so it can be cast again in the same turn");
        assert_eq!(fight.launches(1, 7).len(), 1, "the per-turn count still sees it this turn");
        fight.end_turn_buffs(1);
        assert!(fight.launches(1, 7).is_empty());
    }

    #[test]
    fn the_count_down_touches_only_the_turn_owner_records() {
        let (_, mut fight) = started();
        fight.record_launch(1, 7, None, 1);
        fight.record_launch(MONSTER, 9, None, 3);
        fight.end_turn_buffs(MONSTER);
        assert_eq!(fight.launches(MONSTER, 9)[0].cooldown, 2);
        assert_eq!(fight.launches(1, 7)[0].cooldown, 1);
    }

    /// The states of the monster (number and turns), and whether it has a 950 buff.
    fn monster_states(fight: &Fight) -> (Vec<(i64, i32)>, bool) {
        let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        (m.states.iter().map(|(s, t)| (*s, *t)).collect(), m.buffs.iter().any(|b| b.effect == 950))
    }

    #[test]
    fn a_state_put_with_turns_is_kept_and_its_buff_takes_it_off_when_it_ends() {
        let table = SpellTable::parse("9:1:2:1:1:0:950,0,0,6,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        let put = FightAction::State { caster: 1, target: MONSTER, state: 6, on: true };
        assert!(out.contains(&game(Some(1), put)), "{out:?}");
        assert_eq!(monster_states(&fight), (vec![(6, 2)], true));
        // the state keeps the turns it was put with: the 950 buff is what counts down (spec 47 §4)
        assert!(fight.end_turn_buffs(MONSTER).is_empty(), "the state is still there after one turn");
        assert_eq!(monster_states(&fight), (vec![(6, 2)], true));
        // the packet names the caster in both fields, as the game does (spec 47 §5)
        let lapsed = fight.end_turn_buffs(MONSTER);
        assert_eq!(lapsed, vec![game(None, FightAction::State { caster: 1, target: 1, state: 6, on: false })]);
        assert_eq!(monster_states(&fight), (vec![], false));
    }

    #[test]
    fn a_state_with_zero_turns_is_announced_but_not_kept_and_puts_no_buff() {
        let table = SpellTable::parse("9:1:2:1:1:0:950,0,0,6,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        let put = FightAction::State { caster: 1, target: MONSTER, state: 6, on: true };
        assert!(out.contains(&game(Some(1), put)), "{out:?}");
        assert_eq!(monster_states(&fight), (vec![], false));
    }

    #[test]
    fn a_state_with_negative_turns_lasts_the_whole_fight_without_a_buff() {
        let table = SpellTable::parse("9:1:2:1:1:0:950,0,0,6,-1,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 9, c1, &table, &known);
        assert_eq!(monster_states(&fight), (vec![(6, -1)], false));
        for _ in 0..3 {
            assert!(fight.end_turn_buffs(MONSTER).is_empty());
        }
        assert_eq!(monster_states(&fight), (vec![(6, -1)], false));
    }

    #[test]
    fn effect_951_takes_the_state_off_and_the_950_buffs_with_it_and_leaves_the_others_alone() {
        // spell 9 puts state 6 for 2 turns, spell 11 puts state 7 for 3 turns, spell 10 takes state 6 off
        let table = SpellTable::parse(
            "9:1:2:1:1:0:950,0,0,6,2,0,0d0+0\n11:1:2:1:1:0:950,0,0,7,3,0,0d0+0\n10:1:2:1:1:0:951,0,0,6,0,0,0d0+0\n",
        )
        .unwrap();
        let known = [
            Starting { spell: 9, level: 1, place: 1 },
            Starting { spell: 11, level: 1, place: 2 },
            Starting { spell: 10, level: 1, place: 3 },
        ];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 9, c1, &table, &known);
        fight.cast(1, &g, 11, c1, &table, &known);
        assert_eq!(monster_states(&fight).0, vec![(6, 2), (7, 3)]);
        let out = fight.cast(1, &g, 10, c1, &table, &known);
        let take = FightAction::State { caster: 1, target: MONSTER, state: 6, on: false };
        // the 951 is the third cast of the turn, so its packet has sequence 3
        assert!(out.contains(&game(Some(3), take)), "{out:?}");
        // the game takes every 950 buff of the target off, so the buff of state 7 goes too, and its state stays
        assert_eq!(monster_states(&fight), (vec![(7, 3)], false));
        for _ in 0..5 {
            assert!(fight.end_turn_buffs(MONSTER).is_empty());
        }
        assert_eq!(monster_states(&fight), (vec![(7, 3)], false));
    }

    #[test]
    fn effect_951_on_a_fighter_without_the_state_sends_nothing() {
        let table = SpellTable::parse("10:1:2:1:1:0:951,0,0,6,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 10, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        assert!(fight
            .cast(1, &g, 10, c1, &table, &known)
            .iter()
            .all(|m| !matches!(m, ServerMessage::GameAction { kind: 950, .. })));
        assert_eq!(monster_states(&fight), (vec![], false));
    }

    #[test]
    fn a_state_of_effect_950_from_spell_139_skips_the_foes_of_the_caster() {
        let table = SpellTable::parse("139:1:2:1:1:0:950,0,0,6,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 139, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 139, c1, &table, &known);
        assert!(out.iter().all(|m| !matches!(m, ServerMessage::GameAction { kind: 950, .. })), "{out:?}");
        assert_eq!(monster_states(&fight), (vec![], false));
    }

    #[test]
    fn a_cast_that_needs_a_state_the_caster_lacks_is_refused_and_costs_nothing() {
        let table =
            SpellTable::parse("9:1:2:1:1:0:99,10,10\n").unwrap().with_targets("9:1:-:-:0:0:0:0:0:0:6:-\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 40);
        let ap = fight.fighters[0].ap;
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert_eq!(out, vec![ServerMessage::ActionRefused]);
        assert_eq!((fight.fighters[0].ap, life_of(&fight, MONSTER)), (ap, 40));
        // with the state the same cast goes through
        fight.fighters[0].states.insert(6, 2);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300, .. })), "{out:?}");
        assert_eq!(fight.fighters[0].ap, ap - 2);
    }

    #[test]
    fn a_cast_that_a_state_forbids_is_refused_and_the_same_cast_goes_without_it() {
        let table =
            SpellTable::parse("9:1:2:1:1:0:99,10,10\n").unwrap().with_targets("9:1:-:-:0:0:0:0:0:0:-:8\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].states.insert(8, -1);
        assert_eq!(fight.cast(1, &g, 9, c1, &table, &known), vec![ServerMessage::ActionRefused]);
        assert_eq!(fight.fighters[0].ap, 6, "a refused cast takes no AP");
    }

    #[test]
    fn a_monster_with_a_forbidding_state_does_not_launch_the_spell() {
        let table =
            SpellTable::parse("9:1:2:1:1:0:99,10,10\n").unwrap().with_targets("9:1:-:-:0:0:0:0:0:0:-:8\n").unwrap();
        let level = table.level(9, 1).unwrap().clone();
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        assert!(fight.monster_may_launch(MONSTER, 9, &level, Some(200)), "without the state it may");
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.insert(8, 3);
        assert!(!fight.monster_may_launch(MONSTER, 9, &level, Some(200)));
        assert!(!fight.may_cast_at(&g, MONSTER, 9, &level, 200), "the AI's check refuses it too");
    }

    #[test]
    fn a_monster_with_the_needed_state_may_launch_only_with_it() {
        let table =
            SpellTable::parse("9:1:2:1:1:0:99,10,10\n").unwrap().with_targets("9:1:-:-:0:0:0:0:0:0:6:-\n").unwrap();
        let level = table.level(9, 1).unwrap().clone();
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        assert!(!fight.monster_may_launch(MONSTER, 9, &level, Some(200)));
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().states.insert(6, 1);
        assert!(fight.monster_may_launch(MONSTER, 9, &level, Some(200)));
    }

    #[test]
    fn buffs_count_down_at_the_end_of_the_wearer_turn_and_go_at_zero() {
        let (_, mut fight) = started();
        fight.add_buff(1, 1, 126, 40, 2, 900); // on oneself: 3
        fight.add_buff(MONSTER, 1, 157, 10, 2, 900); // on a monster: 2
        fight.end_turn_buffs(1);
        fight.end_turn_buffs(1);
        assert_eq!(fight.fighters[0].buffs.len(), 1);
        assert_eq!(fight.fighters[1].buffs[0].turns, 2, "the monster's buff waits for the monster's turns");
        fight.end_turn_buffs(1);
        assert!(fight.fighters[0].buffs.is_empty());
        fight.end_turn_buffs(MONSTER);
        fight.end_turn_buffs(MONSTER);
        assert!(fight.fighters[1].buffs.is_empty());
    }

    #[test]
    fn a_shield_counts_down_on_its_caster_turn_and_a_monster_buff_of_zero_turns_lasts() {
        let (_, mut fight) = started();
        // a shield spell (1) cast by the character on the monster: one more turn, counted at the character's turns
        let b = fight.add_buff(MONSTER, 1, 265, 10, 1, 1);
        assert_eq!(b.turns, 2);
        fight.end_turn_buffs(MONSTER);
        assert_eq!(fight.fighters[1].buffs.len(), 1, "the wearer's turn does not count it");
        fight.end_turn_buffs(1);
        fight.end_turn_buffs(1);
        assert!(fight.fighters[1].buffs.is_empty());
        // a monster's buff of 0 turns, cast by another: -1, never goes
        let b = fight.add_buff(MONSTER, 1, 126, 5, 0, 900);
        assert_eq!(b.turns, -1);
        for _ in 0..5 {
            fight.end_turn_buffs(MONSTER);
        }
        assert_eq!(fight.fighters[1].buffs.len(), 1);
    }

    #[test]
    fn an_armour_takes_damage_off_and_is_announced_before_the_life() {
        let table = SpellTable::parse("9:1:2:1:1:0:97,20,20\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 40);
        // an armour of 10 that counts for every element, with the monster's own characteristics (none): 10
        fight.add_buff(MONSTER, MONSTER, 265, 10, 2, 900);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert_eq!(life_of(&fight, MONSTER), 30);
        let armour = game(Some(1), FightAction::Armour { caster: 1, target: MONSTER, amount: 10 });
        let life = game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 });
        let at = out.iter().position(|m| *m == armour).expect("the armour is announced");
        assert_eq!(out[at + 1], life);
        // a fire armour (spell 1) does not count against earth
        let (g, mut fight) = started();
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 40);
        fight.add_buff(MONSTER, MONSTER, 265, 10, 2, 1);
        fight.cast(1, &g, 9, c1, &table, &known);
        assert_eq!(life_of(&fight, MONSTER), 20);
    }

    #[test]
    fn an_unbewitch_takes_off_the_debuffable_buffs_and_keeps_the_others() {
        let (_g, mut fight) = started();
        fight.add_buff(MONSTER, 1, 126, 10, 3, 115);
        fight.add_buff(MONSTER, 1, 126, 5, 3, 431);
        fight.add_buff(MONSTER, 1, 126, 7, 3, 52);
        fight.add_buff(MONSTER, 1, 127, 2, 3, 900);
        let out = fight.unbewitch(1, MONSTER, 1);
        let left: Vec<(u32, i64, u32)> = fight
            .fighters
            .iter()
            .find(|f| f.id == MONSTER)
            .unwrap()
            .buffs
            .iter()
            .map(|b| (b.effect, b.value, b.spell))
            .collect();
        assert_eq!(left, vec![(126, 5, 431), (127, 2, 900)], "the 127 of another spell cannot be taken off");
        assert_eq!(out, vec![game(Some(1), FightAction::Unbewitch { caster: 1, target: MONSTER })]);
    }

    #[test]
    fn the_debuffable_flag_follows_the_game_add_buff_rules() {
        let (_g, mut fight) = started();
        // a listed spell makes any effect debuffable
        assert!(fight.add_buff(1, 1, 126, 5, 2, 115).debuffable);
        // the losses 101 and 127 are debuffable only when a listed spell put them
        assert!(!fight.add_buff(1, 1, 101, 5, 2, 900).debuffable);
        assert!(fight.add_buff(1, 1, 101, 5, 2, 1).debuffable);
        assert!(!fight.add_buff(1, 1, 127, 5, 2, 900).debuffable);
        assert!(fight.add_buff(1, 1, 127, 5, 2, 127).debuffable);
        // the effects 606, 607, 608, 609, 611, 125 and 114 are debuffable whatever the spell
        for effect in [606, 607, 608, 609, 611, 125, 114] {
            assert!(fight.add_buff(1, 1, effect, 5, 2, 900).debuffable, "effect {effect}");
        }
        // the effect 293 never is, not even with a listed spell
        assert!(!fight.add_buff(1, 1, 293, 5, 2, 1).debuffable);
        assert!(!fight.add_buff(1, 1, 293, 5, 2, 900).debuffable);
        // any other effect takes the caller's flag, which the callers we read pass as true
        assert!(fight.add_buff(1, 1, 126, 5, 2, 900).debuffable);
    }

    #[test]
    fn an_unbewitch_on_oneself_undoes_an_ap_loss_put_back_and_says_it() {
        let (_g, mut fight) = started();
        fight.add_buff(1, 1, 168, 2, 3, 900);
        let out = fight.unbewitch(1, 1, 1);
        assert_eq!(ap_of(&fight, 1), 6 + 2, "the 168 loss is taken off: the AP goes up by it");
        assert!(
            out.contains(&game(Some(1), FightAction::Points { kind: 111, actor: 1, target: 1, delta: 2, turns: None }))
        );
        assert!(fight.fighters[0].buffs.is_empty());
    }

    #[test]
    fn a_vitality_buff_adds_to_life_and_maximum_life_and_goes_back_when_it_ends() {
        let (_g, mut fight) = started();
        let (life, max) = (life_of(&fight, 1), fight.fighters[0].max_life);
        fight.add_buff(1, MONSTER, 125, 20, 1, 900);
        assert_eq!((life_of(&fight, 1), fight.fighters[0].max_life), (life + 20, max + 20));
        fight.end_turn_buffs(1);
        assert_eq!((life_of(&fight, 1), fight.fighters[0].max_life), (life, max));
    }

    #[test]
    fn a_vitality_spell_on_oneself_raises_the_life_and_the_maximum_by_its_value() {
        let table = SpellTable::parse("8:1:2:0:0:0:125,20,20,3,0,0d0+20\n").unwrap();
        let known = [Starting { spell: 8, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let (life, max) = (life_of(&fight, 1), fight.fighters[0].max_life);
        fight.cast(1, &g, 8, 200, &table, &known);
        assert_eq!((life_of(&fight, 1), fight.fighters[0].max_life), (life + 20, max + 20));
    }

    #[test]
    fn the_life_saved_after_the_fight_leaves_out_the_vitality_buffs() {
        let (_g, mut fight) = started();
        let life = life_of(&fight, 1);
        fight.add_buff(1, 1, 125, 20, 5, 900);
        assert_eq!(fight.hero_life(1), life);
    }

    #[test]
    fn a_characteristic_steal_gives_the_loss_to_the_target_and_the_gain_to_the_caster() {
        let table = SpellTable::parse("8:1:2:1:1:0:271,15,15,2,0,0d0+15\n").unwrap();
        let known = [Starting { spell: 8, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 8, c1, &table, &known);
        assert_eq!(fight.total_stats(MONSTER).effect(formulas::id::STRENGTH), -15);
        assert_eq!(fight.total_stats(1).effect(formulas::id::STRENGTH), 15);
        let gain = FightAction::Buff { effect: 118, caster: 1, target: 1, value: 15, turns: 3 };
        assert!(out.contains(&game(Some(1), gain)));
    }

    #[test]
    fn the_gie_duration_is_the_stored_turns_after_the_local_changes_of_add_buff() {
        assert_eq!(local_buff_turns(3, 1, 1, 126, 900), 2, "a buff on oneself loses one turn in the GIE");
        assert_eq!(local_buff_turns(3, 1, 2, 126, 900), 3, "a buff on another fighter keeps its turns");
        assert_eq!(local_buff_turns(2, 1, 2, 126, 1), 1, "a shield spell cast on someone else loses one turn");
        assert_eq!(local_buff_turns(2, 1, 1, 950, 900), 2, "effect 950 has no local change");
        assert_eq!(local_buff_turns(2, 1, 1, 126, 446), 2, "spell 446 has no local change");
        assert_eq!(local_buff_turns(2, 1, 1, 101, 101), 1, "spell 101 takes one turn off when not 0");
        assert_eq!(local_buff_turns(0, 1, 1, 101, 101), 0, "spell 101 keeps 0");
    }

    #[test]
    fn a_plain_buff_on_oneself_announces_a_gie_with_the_turns_left_after_the_local_change() {
        let (_g, mut fight) = started();
        let e = spells::Effect { turns: 2, ..spells::Effect::new(126, 40, 40) };
        let out = fight.buff_effect(1, 1, &e, 40, 900, 7);
        assert!(
            out.contains(&game(Some(7), FightAction::Buff { effect: 126, caster: 1, target: 1, value: 40, turns: 3 }))
        );
        let gie = BuffPacket {
            effect: 126,
            target: 1,
            fields: vec!["40".into(), "".into(), "".into(), "".into()],
            duration: 2,
            spell: 900,
        };
        assert!(out.contains(&ServerMessage::FightBuff(gie)));
    }

    #[test]
    fn a_buff_of_a_shield_cast_on_a_monster_announces_one_turn_less_than_it_lasts() {
        let (_g, mut fight) = started();
        let e = spells::Effect { turns: 2, ..spells::Effect::new(117, 2, 2) };
        let out = fight.buff_effect(1, MONSTER, &e, 2, 1, 7);
        let gie = BuffPacket {
            effect: 117,
            target: MONSTER,
            fields: vec!["2".into(), "".into(), "".into(), "".into()],
            duration: 2,
            spell: 1,
        };
        assert!(out.contains(&ServerMessage::FightBuff(gie)));
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs[0].turns, 3);
    }

    #[test]
    fn the_gie_body_of_each_family_reads_the_raw_arguments_of_its_line() {
        let buff = |effect: u32| Buff {
            effect,
            value: 7,
            turns: 3,
            caster: 1,
            spell: 900,
            debuffable: true,
            over_time: None,
            on_hit: None,
            state: None,
        };
        // the body as the game writes it: each field followed by its `;`
        let body = |b: &Buff, spell: u32, line: Option<&Effect>| -> String {
            gie_fields(b, spell, line).iter().map(|f| format!("{f};")).collect()
        };
        let line = |id: u32, min: i64, max: i64, third: i64| Effect { third, ..Effect::new(id, min, max) };
        assert_eq!(body(&buff(79), 900, Some(&line(79, 10, 20, 30))), "10;20;30;;", "79: value;max;chance");
        assert_eq!(body(&buff(91), 900, Some(&line(91, 5, 9, 0))), "5;9;;;", "91: value;max");
        assert_eq!(body(&buff(91), 900, Some(&line(91, 5, -1, 0))), "5;;;;", "a max of -1 leaves the max out");
        assert_eq!(body(&buff(96), 82, Some(&line(96, 5, 9, 0))), "5;;;;", "spell 82 leaves the max out");
        assert_eq!(body(&buff(107), 94, Some(&line(107, 5, 9, 0))), "5;;;;", "spell 94 leaves the max out");
        assert_eq!(body(&buff(114), 900, Some(&line(114, 4, 6, 0))), "4;6;;;");
        let dice = |text: &str| Effect { dice: spells::Dice::parse(text), ..Effect::new(108, 0, 0) };
        assert_eq!(body(&buff(108), 900, Some(&dice("2d6+3"))), "5;15;15;;", "108: min, max, max");
        assert_eq!(body(&buff(606), 900, Some(&dice("2d6+3"))), "5;15;15;;");
        assert_eq!(body(&buff(611), 900, Some(&Effect::new(611, 0, 0))), "0;0;0;;", "no dice gives 0;0");
        assert_eq!(body(&buff(608), 900, Some(&dice("3d0+0"))), "3;0;0;;", "getMinJet and getMaxJet, not the draw");
        assert_eq!(body(&buff(950), 900, Some(&line(950, 1, 2, 7))), "7;;7;;", "950 writes its third value twice");
        assert_eq!(body(&buff(788), 900, Some(&line(788, 125, 4, 9))), ";4;9;;", "788 starts with an empty field");
        assert_eq!(body(&buff(106), 900, Some(&line(106, 2, 10, 0))), "-1;7;10;;", "106 keeps the drawn value");
        assert_eq!(body(&buff(117), 900, Some(&line(117, 2, 2, 0))), "7;;;;", "the default takes the drawn value");
        assert_eq!(body(&buff(101), 900, None), "7;;;;", "a loss of AP or MP has no line");
    }

    #[test]
    fn a_chatiment_put_on_a_fighter_adds_its_characteristic_when_the_fighter_takes_damage() {
        // the effect 606 (characteristic 118, dice 1d1+5) then a damage of 10 in one cast: the target takes the 10 and
        // gets 118 at 6 for the rest of the fight, announced before its life is taken (the game's order)
        let table = SpellTable::parse("7:1:2:1:1:0:606,118,0,3,0,1d1+5|96,10,10\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 50);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert_eq!(life_of(&fight, MONSTER), 40);
        let added = fight
            .fighters
            .iter()
            .find(|f| f.id == MONSTER)
            .unwrap()
            .buffs
            .iter()
            .any(|b| b.effect == 118 && b.value == 6 && b.turns == -1 && b.caster == 1);
        assert!(added, "the characteristic is added with the roll and no turn count");
        let buff = game(Some(1), FightAction::Buff { effect: 118, caster: 1, target: MONSTER, value: 6, turns: -1 });
        let hit = game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 });
        let at = out.iter().position(|m| *m == buff).expect("the GA 7 is sent");
        assert!(out.iter().position(|m| *m == hit).unwrap() > at, "the buff is announced before the damage");
    }

    /// A monster with `life` out of 50 (the fixture's monsters have 50 at most).
    fn monster_with_life(fight: &mut Fight, life: i64) {
        let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        m.max_life = 50;
        m.life = life;
    }

    /// The line of the effect 79 with the damage factor `dom`, the heal factor `heal` and the heal chance `chance`.
    fn line_79(dom: i64, heal: i64, chance: i64) -> Effect {
        Effect { turns: 3, third: chance, ..Effect::new(79, dom, heal) }
    }

    /// The line of the effect 788 for characteristic `stat`, with the cap `max` and 4 turns.
    fn line_788(stat: i64, max: i64) -> Effect {
        Effect { turns: 4, ..Effect::new(788, stat, max) }
    }

    #[test]
    fn the_79_with_chance_0_multiplies_the_damage_and_the_life_takes_it() {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 50);
        fight.put_reacting(1, MONSTER, &line_79(3, 2, 0), 900);
        let (raw, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
        assert_eq!(raw, 30, "the damage times the damage factor");
        assert!(out.is_empty(), "the 79 sends nothing of its own at the hit");
        let v = fight.take_life(MONSTER, raw);
        assert_eq!(v, 30);
        assert_eq!(life_of(&fight, MONSTER), 20);
    }

    #[test]
    fn the_79_with_chance_100_turns_the_damage_into_a_heal_capped_at_the_missing_life() {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 40);
        fight.put_reacting(1, MONSTER, &line_79(1, 2, 100), 900);
        let (raw, _) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
        // the heal is the damage times 2 (20), cut at the life missing (10) at the hit
        assert_eq!(raw, -10, "the heal is the damage times the heal factor, cut at the life missing");
        let taken = fight.take_life(MONSTER, raw);
        assert_eq!(taken, -10, "the life is healed by that much");
        assert_eq!(life_of(&fight, MONSTER), 50);
    }

    #[test]
    fn the_79_heal_is_not_above_the_missing_life_when_only_a_little_is_missing() {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 45);
        fight.put_reacting(1, MONSTER, &line_79(1, 2, 100), 900);
        let (raw, _) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
        assert_eq!(fight.take_life(MONSTER, raw), -5);
        assert_eq!(life_of(&fight, MONSTER), 50);
    }

    #[test]
    fn the_79_draw_is_under_the_chance_about_as_often_as_the_chance() {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 20);
        fight.put_reacting(1, MONSTER, &line_79(1, 1, 30), 900);
        let heals = (0..2000u64).filter(|&seed| fight.on_hit_buffs(1, MONSTER, seed, 1, 900, 10).0 < 0).count();
        assert!((520..=680).contains(&heals), "about 30% of 2000 draws heal, got {heals}");
    }

    #[test]
    fn a_79_with_turns_gives_a_buff_of_value_minus_one_and_a_79_without_turns_gives_none() {
        let table = SpellTable::parse("7:1:2:1:1:0:79,3,2,3,0,1d1+0|96,10,10\n").unwrap();
        let no_turns = SpellTable::parse("7:1:2:1:1:0:79,3,2,0,0,1d1+0|96,10,10\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 50);
        fight.cast(1, &g, 7, c1, &table, &known);
        let buff =
            fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs.iter().find(|b| b.effect == 79).cloned();
        // the game's count of turns (add_buff) may add one on the way: only the value and that it lasts are checked
        assert!(buff.is_some_and(|b| b.value == -1 && b.turns > 0), "a 79 with turns puts a buff of -1");
        assert_eq!(life_of(&fight, MONSTER), 20, "the cast's damage of 10 is multiplied by 3 on the way");

        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 50);
        fight.cast(1, &g, 7, c1, &no_turns, &known);
        let has = fight.fighters.iter().any(|f| f.id == MONSTER && f.buffs.iter().any(|b| b.effect == 79));
        assert!(!has, "a 79 with no turns puts no buff");
        assert_eq!(life_of(&fight, MONSTER), 40, "and the damage is not multiplied");
    }

    #[test]
    fn the_788_gives_half_the_damage_of_a_character_as_a_buff_of_5_turns_and_stops_at_the_cap() {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 50);
        fight.put_reacting(1, MONSTER, &line_788(118, 8), 900);
        let (raw, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
        assert_eq!(raw, 10, "the 788 does not change the damage");
        let gain = game(Some(1), FightAction::Buff { effect: 118, caster: 1, target: MONSTER, value: 5, turns: 5 });
        assert!(out.contains(&gain), "the characteristic goes up by the half of the damage");
        assert_eq!(fight.punishment_of(MONSTER, 118), 5);
        let (_, again) = fight.on_hit_buffs(1, MONSTER, 7, 2, 900, 10);
        let capped = game(Some(2), FightAction::Buff { effect: 118, caster: 1, target: MONSTER, value: 3, turns: 5 });
        assert!(again.contains(&capped), "the second gain is cut to the cap of 8 less the 5 already given");
        assert_eq!(fight.punishment_of(MONSTER, 118), 8);
        let (_, third) = fight.on_hit_buffs(1, MONSTER, 7, 3, 900, 10);
        assert!(third.is_empty(), "at the cap nothing is gained");
        assert_eq!(fight.punishment_of(MONSTER, 118), 8);
    }

    #[test]
    fn the_788_gains_the_whole_damage_from_a_monster_and_the_gains_are_kept_per_fighter() {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 50);
        fight.put_reacting(MONSTER, 1, &line_788(118, 100), 900);
        let (_, out) = fight.on_hit_buffs(MONSTER, 1, 7, 1, 900, 10);
        let gain = game(Some(1), FightAction::Buff { effect: 118, caster: MONSTER, target: 1, value: 10, turns: 5 });
        assert!(out.contains(&gain), "a monster gives the whole damage");
        assert_eq!(fight.punishment_of(1, 118), 10, "the gain is kept on the character");
        assert_eq!(fight.punishment_of(MONSTER, 118), 0, "and not on the monster");
    }

    #[test]
    fn the_788_gives_life_with_the_game_packet_and_the_life_stops_at_the_maximum() {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 48);
        fight.put_reacting(1, MONSTER, &line_788(125, 20), 900);
        let (_, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
        let life = game(Some(1), FightAction::Points { kind: 110, actor: 1, target: MONSTER, delta: 5, turns: None });
        assert!(out.contains(&life), "the packet carries the whole gain, as the game's");
        assert_eq!(life_of(&fight, MONSTER), 50);
        assert_eq!(fight.punishment_of(MONSTER, 125), 5, "the total of the gain is kept as the game keeps it");
        assert!(
            !fight.fighters.iter().any(|f| f.id == MONSTER && f.buffs.iter().any(|b| b.effect == 125 && b.turns == 5)),
            "a gain of life puts no buff"
        );
    }

    #[test]
    fn the_788_gain_of_life_is_sent_even_at_full_life() {
        // the game sends the gain whatever the life is; the life itself stays at the maximum (its `setPdv`)
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 50);
        fight.put_reacting(1, MONSTER, &line_788(125, 20), 900);
        let (_, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
        let life = game(Some(1), FightAction::Points { kind: 110, actor: 1, target: MONSTER, delta: 5, turns: None });
        assert!(out.contains(&life));
        assert_eq!(life_of(&fight, MONSTER), 50);
    }

    #[test]
    fn a_negative_788_gain_takes_the_life_and_the_total_down() {
        // the damage became a heal before the 788 (a 79 of -10 on a hit): the gain is -5 and it is subtracted
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 40);
        fight.put_reacting(1, MONSTER, &line_788(125, 20), 900);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().punishments.push((125, 8));
        let (_, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, -10);
        let life = game(Some(1), FightAction::Points { kind: 110, actor: 1, target: MONSTER, delta: -5, turns: None });
        assert!(out.contains(&life), "the packet carries the negative gain");
        assert_eq!(life_of(&fight, MONSTER), 35);
        assert_eq!(fight.punishment_of(MONSTER, 125), 3);
    }

    #[test]
    fn the_788_does_not_trigger_for_the_spells_of_its_list() {
        for spell in [66, 71, 196, 213, 181, 200] {
            let (_g, mut fight) = started();
            monster_with_life(&mut fight, 50);
            fight.put_reacting(1, MONSTER, &line_788(118, 8), 900);
            let (_, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, spell, 10);
            assert!(out.is_empty(), "spell {spell} gives no gain");
            assert_eq!(fight.punishment_of(MONSTER, 118), 0);
        }
    }

    #[test]
    fn the_788_gain_is_taken_from_the_damage_after_the_79_multiplies_it() {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 50);
        fight.put_reacting(1, MONSTER, &line_79(2, 1, 0), 900);
        fight.put_reacting(1, MONSTER, &line_788(118, 100), 900);
        let (raw, out) = fight.on_hit_buffs(1, MONSTER, 7, 1, 900, 10);
        assert_eq!(raw, 20);
        let gain = game(Some(1), FightAction::Buff { effect: 118, caster: 1, target: MONSTER, value: 10, turns: 5 });
        assert!(out.contains(&gain), "the character's half of the 20 that the 79 made");
    }

    #[test]
    fn the_788_with_a_cast_puts_its_buff_and_the_damage_of_the_same_cast_gives_the_gain() {
        let table = SpellTable::parse("7:1:2:1:1:0:788,118,8,4,0,1d1+0|96,10,10\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 50);
        let out = fight.cast(1, &g, 7, c1, &table, &known);
        assert_eq!(life_of(&fight, MONSTER), 40);
        assert_eq!(fight.punishment_of(MONSTER, 118), 5);
        let gain = game(Some(1), FightAction::Buff { effect: 118, caster: 1, target: MONSTER, value: 5, turns: 5 });
        let hit = game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 });
        assert!(
            out.iter().position(|m| *m == gain) < out.iter().position(|m| *m == hit),
            "the gain comes before the life is taken"
        );
    }
    #[test]
    fn the_roll_of_a_chatiment_is_the_maximum_with_782_on_the_target_and_the_minimum_with_781_on_the_caster() {
        let line = Effect { dice: spells::Dice::parse("2d6+3"), ..Effect::new(606, 118, 0) };
        let (_, mut fight) = started();
        let roll = fight.on_hit_jet(1, MONSTER, &line, 7);
        assert!((5..=15).contains(&roll), "a draw of 2d6+3 is from 5 to 15");
        fight.add_buff(MONSTER, 1, 782, 0, 1, 900);
        assert_eq!(fight.on_hit_jet(1, MONSTER, &line, 7), 15, "782 on the target: the maximum");
        let (_, mut fight) = started();
        fight.add_buff(1, 1, 781, 0, 1, 900);
        assert_eq!(fight.on_hit_jet(1, MONSTER, &line, 7), 5, "781 on the caster: the minimum");
    }

    #[test]
    fn the_788_with_125_sends_a_gie108_with_one_turn_less_and_only_then() {
        let b = Buff {
            effect: 788,
            value: 0,
            turns: 3,
            caster: 1,
            spell: 900,
            debuffable: true,
            over_time: None,
            on_hit: None,
            state: None,
        };
        let with = Effect { third: 9, ..Effect::new(788, 125, 4) };
        assert_eq!(
            gie_side_packet(&b, 5, 900, &with),
            Some(BuffPacket {
                effect: 108,
                target: 5,
                fields: vec!["4".into(), "".into(), "".into(), "".into()],
                duration: 2,
                spell: 900
            })
        );
        assert_eq!(gie_side_packet(&b, 5, 900, &Effect::new(788, 12, 4)), None, "another first argument sends none");
        assert_eq!(gie_side_packet(&b, 5, 900, &Effect::new(79, 125, 4)), None, "only the effect 788");
    }

    #[test]
    fn a_gie_duration_keeps_the_local_change_and_a_damage_with_turns_announces_its_packet() {
        let b = Buff {
            effect: 79,
            value: -1,
            turns: 3,
            caster: 1,
            spell: 900,
            debuffable: true,
            over_time: None,
            on_hit: None,
            state: None,
        };
        let line = Effect { third: 30, ..Effect::new(79, 10, 20) };
        assert_eq!(gie_packet(&b, 1, 1, 900, Some(&line)).duration, 2, "on oneself: one turn less");
        assert_eq!(gie_packet(&b, 5, 1, 900, Some(&line)).duration, 3, "on another fighter: the stored turns");
        let (_g, mut fight) = started();
        let e = Effect { turns: 2, ..Effect::new(96, 3, 9) };
        let out = fight.put_over_time(1, MONSTER, &e, 40, 900);
        let gie = BuffPacket {
            effect: 96,
            target: MONSTER,
            fields: vec!["3".into(), "9".into(), "".into(), "".into()],
            duration: 2,
            spell: 900,
        };
        assert_eq!(out, vec![ServerMessage::FightBuff(gie)], "the packet only, with the line's raw values");
        let held = &fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().buffs[0];
        assert!(held.over_time.is_some(), "the buff still acts at the start of the holder's turn");
    }

    #[test]
    fn passing_the_turn_counts_down_the_character_buffs() {
        let (g, mut fight) = started();
        let table = SpellTable::default();
        fight.add_buff(1, 1, 126, 40, 1, 900); // 2 turns
        fight.pass(1, &g, &table);
        assert_eq!(fight.fighters[0].buffs[0].turns, 1);
    }

    /// Two characters (1 and 2) in a fight that started: the first one plays first.
    fn started_two() -> (Grid, Fight) {
        let g = grid();
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
        assert!(fight.join_hero(2, hero()).is_some());
        fight.set_ready(1, true);
        fight.set_ready(2, true);
        (g, fight)
    }

    fn info_of(code: &str, params: &str) -> ServerMessage {
        ServerMessage::Info { code: code.to_owned(), params: Some(params.to_owned()) }
    }

    #[test]
    fn the_turn_of_a_connected_character_passes_by_itself_after_the_turn_time_and_two_seconds() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        assert_eq!(fight.order[fight.current], 1);
        let t0 = 1_000_000;
        fight.mark_clock(t0);
        assert!(!fight.turn_over(t0 + 31_999), "not yet");
        assert!(fight.turn_over(t0 + 32_000), "its time is up");
        let out = fight.pass_on_time(&g, &table);
        assert!(out.contains(&ServerMessage::TurnFinished(1)), "{out:?}");
        assert!(out.contains(&ServerMessage::TurnStarted { id: 2, time_ms: TURN_MS }), "{out:?}");
        assert_eq!(fight.order[fight.current], 2);
    }

    #[test]
    fn the_time_left_of_a_turn_counts_down_from_the_mark_and_goes_to_the_reconnection() {
        let (_g, mut fight) = started_two();
        let t0 = 1_000_000;
        fight.mark_clock(t0);
        assert_eq!(fight.turn_time_left(t0), TURN_MS);
        assert_eq!(fight.turn_time_left(t0 + 10_000), 20_000);
        assert_eq!(fight.turn_time_left(t0 + 40_000), 0, "never below zero");
        let packets = fight.rejoin(2, t0 + 10_000);
        assert!(packets.contains(&ServerMessage::TurnStarted { id: 1, time_ms: 20_000 }), "{packets:?}");
    }

    #[test]
    fn each_turn_is_marked_at_its_own_start_and_the_mark_of_the_last_turn_does_not_carry_over() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        let t0 = 1_000_000;
        fight.mark_clock(t0);
        fight.pass(1, &g, &table);
        assert_eq!(fight.order[fight.current], 2);
        fight.mark_clock(t0 + 5_000);
        assert!(!fight.turn_over(t0 + 32_000), "the turn of character 2 began at +5 s");
        assert!(fight.turn_over(t0 + 37_000));
        fight.pass(2, &g, &table);
        assert_eq!(fight.order[fight.current], 1, "the turns come back to character 1");
        fight.mark_clock(t0 + 40_000);
        assert!(!fight.turn_over(t0 + 71_999), "the new turn of character 1 began at +40 s");
        assert!(fight.turn_over(t0 + 72_000));
    }

    #[test]
    fn an_action_after_the_turn_time_ends_the_turn_in_place_of_the_action() {
        let (_g, mut fight) = started_two();
        let t0 = 1_000_000;
        fight.mark_clock(t0);
        assert!(!fight.turn_expired(1, t0 + 29_999));
        assert!(fight.turn_expired(1, t0 + 30_000));
        assert!(!fight.turn_expired(2, t0 + 30_000), "not its turn");
    }

    #[test]
    fn the_placement_starts_the_fight_by_itself_when_its_time_is_up() {
        let g = grid();
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
        let t0 = 1_000_000;
        fight.start_placement(t0);
        assert!(!fight.placement_over(t0 + 44_999), "not yet");
        assert!(fight.placement_over(t0 + 45_000), "its time is up");
        let started = fight.start_on_time();
        assert!(started.contains(&ServerMessage::FightStarted), "{started:?}");
        assert!(started.contains(&ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS }), "{started:?}");
        assert!(fight.started);
        assert!(!fight.placement_over(t0 + 60_000), "a started fight has no placement time");
        assert!(fight.start_on_time().is_empty());
    }

    #[test]
    fn a_fight_started_by_its_ready_characters_is_not_started_by_the_placement_clock() {
        let g = grid();
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
        assert!(fight.join_hero(2, hero()).is_some());
        let t0 = 1_000_000;
        fight.start_placement(t0);
        fight.set_ready(1, true);
        fight.set_ready(2, true);
        assert!(!fight.placement_over(t0 + 60_000));
        assert!(fight.start_on_time().is_empty());
    }

    #[test]
    fn a_disconnected_character_whose_turn_it_is_passes_it_and_the_fight_is_told() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        let out = fight.disconnect(1, "Alfa", &g, &table);
        assert_eq!(out[0], info_of("1182", "Alfa~20"));
        assert!(out.contains(&ServerMessage::TurnFinished(1)), "{out:?}");
        assert!(out.contains(&ServerMessage::TurnStarted { id: 2, time_ms: TURN_MS }), "{out:?}");
        assert_eq!(fight.away.get(&1).map(|a| a.turns), Some(20));
        // a second mark of the same character says nothing
        assert!(fight.disconnect(1, "Alfa", &g, &table).is_empty());
    }

    #[test]
    fn a_disconnected_character_that_is_not_playing_only_gets_the_message() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        assert_eq!(fight.disconnect(2, "Beta", &g, &table), vec![info_of("1182", "Beta~20")]);
        assert_eq!(fight.current, 0, "the first character still plays");
    }

    #[test]
    fn the_turn_of_an_away_character_counts_down_and_passes_after_the_turn_time_and_two_seconds() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        fight.disconnect(2, "Beta", &g, &table);
        // the first character passes: the monsters play and the turn comes back to the away one
        fight.pass(1, &g, &table);
        assert_eq!(fight.order[fight.current], 2);
        let t0 = 1_000_000;
        let tick = fight.away_clock(t0);
        assert_eq!((tick.messages, tick.due), (vec![info_of("0162", "Beta~19")], false));
        let tick = fight.away_clock(t0 + 31_999);
        assert_eq!((tick.messages, tick.due), (Vec::new(), false), "not yet");
        let tick = fight.away_clock(t0 + 32_000);
        assert_eq!((tick.messages, tick.due), (Vec::new(), true), "its time is up");
        let out = fight.pass_away(&g, &table);
        assert!(out.contains(&ServerMessage::TurnFinished(2)), "{out:?}");
        assert!(out.contains(&ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS }), "{out:?}");
        let tick = fight.away_clock(t0 + 40_000);
        assert_eq!((tick.messages, tick.due), (Vec::new(), false), "the first character plays: nothing is counted");
    }

    #[test]
    fn the_count_of_an_away_character_reaches_zero_on_the_twentieth_turn_and_then_it_leaves_dead() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        fight.disconnect(2, "Beta", &g, &table);
        fight.pass(1, &g, &table);
        let mut t = 1_000_000;
        // one start of its turn per round: the count goes 19, 18, ..., 1 with a message, then 0 with the removal
        for left in (0..20).rev() {
            let tick = fight.away_clock(t);
            if left == 0 {
                assert!(tick.gone, "the count is at zero: it leaves the fight");
                assert!(tick.messages.is_empty(), "no count message at zero");
                let out = fight.leave_away(&g, &table);
                assert!(!fight.is_alive(2), "it is dead");
                assert!(fight.has_left(2) && !fight.away.contains_key(&2), "it is out of the fight");
                assert!(out.contains(&ServerMessage::TurnFinished(2)), "its turn passed: {out:?}");
                assert!(out.contains(&ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS }), "{out:?}");
                assert!(fight.outcome().is_none(), "the fight goes on: the first character and the monsters live");
                return;
            }
            assert!(!tick.gone);
            assert_eq!(tick.messages, vec![info_of("0162", &format!("Beta~{left}"))]);
            t += 32_000;
            assert!(fight.away_clock(t).due, "its time is up");
            fight.pass_away(&g, &table);
            fight.pass(1, &g, &table);
            t += 1_000;
        }
        panic!("the count never reached zero");
    }

    #[test]
    fn the_sixth_disconnection_in_the_same_fight_makes_the_character_leave_and_the_fifth_only_marks() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        for _ in 0..4 {
            fight.disconnect(2, "Beta", &g, &table);
            fight.rejoin(2, 0);
        }
        // the fifth mark is an ordinary one: the count of 20 and the message
        let fifth = fight.disconnect(2, "Beta", &g, &table);
        assert_eq!(fifth[0], info_of("1182", "Beta~20"), "{fifth:?}");
        assert!(fight.away.contains_key(&2) && !fight.has_left(2));
        fight.rejoin(2, 0);
        // the sixth one: no message about the count, the character is dead and out
        let sixth = fight.disconnect(2, "Beta", &g, &table);
        assert!(!sixth.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "1182")), "{sixth:?}");
        assert!(fight.has_left(2) && !fight.is_alive(2) && !fight.away.contains_key(&2));
        assert!(sixth.contains(&fight.states()), "the others get the death in the states");
        assert!(fight.outcome().is_none(), "the first character lives");
    }

    #[test]
    fn a_character_that_left_the_fight_dead_is_not_found_in_it_by_the_registry() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        fight.leave(2, &g, &table);
        assert!(fight.has_left(2));
        // the second leave of the same character says nothing
        assert!(fight.leave(2, &g, &table).is_empty());
    }

    #[test]
    fn a_character_that_comes_back_takes_its_count_off_and_gets_the_fight_in_order() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        fight.disconnect(2, "Beta", &g, &table);
        let order = fight.order.clone();
        let packets = fight.rejoin(2, 0);
        assert!(!fight.away.contains_key(&2));
        assert_eq!(
            packets[0],
            ServerMessage::FightJoined(FightJoin {
                state: 3,
                cancel_button: false,
                duel: false,
                spectator: false,
                time_ms: 0,
                kind: KIND_MONSTERS,
            })
        );
        assert!(matches!(packets[1], ServerMessage::MapActors(_)), "{packets:?}");
        assert_eq!(packets[2], ServerMessage::FightStarted);
        assert_eq!(packets[3], ServerMessage::TurnOrder(order));
        assert_eq!(packets[4], ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS });
    }

    #[test]
    fn a_character_that_comes_back_into_a_placement_gets_the_join_the_fighters_and_the_places() {
        let g = grid();
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
        let packets = fight.rejoin(1, 0);
        assert!(matches!(packets[0], ServerMessage::FightJoined(FightJoin { state: 2, .. })), "{packets:?}");
        assert!(matches!(packets[1], ServerMessage::MapActors(_)), "{packets:?}");
        assert!(matches!(packets[2], ServerMessage::FightPlaces(_)), "{packets:?}");
        assert_eq!(packets.len(), 3);
    }

    #[test]
    fn the_buffs_of_the_characters_come_before_the_monsters_and_a_fight_long_buff_is_announced_with_999() {
        let (_g, mut fight) = started_two();
        fight.add_buff(FIRST_MONSTER_ID, 1, 126, 5, -1, 900);
        fight.add_buff(2, 1, 126, 40, 2, 901);
        let targets: Vec<(i64, i64)> = fight
            .resent_buffs()
            .into_iter()
            .filter_map(|m| match m {
                ServerMessage::FightBuff(b) => Some((b.target, b.duration)),
                _ => None,
            })
            .collect();
        assert_eq!(targets, vec![(2, 2), (FIRST_MONSTER_ID, 999)]);
    }

    #[test]
    fn the_nearest_friend_that_is_no_summon_is_the_nearest_living_ally() {
        let (g, mut fight) = started();
        // A third monster of the monsters' team, cell far from the first; the second one is nearer.
        let mut far = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID).unwrap().clone();
        far.id = FIRST_MONSTER_ID - 7;
        far.cell = 10;
        fight.fighters.push(far);
        set_cell(&mut fight, FIRST_MONSTER_ID, 300);
        set_cell(&mut fight, FIRST_MONSTER_ID - 1, next_to(&g, 300));
        assert_eq!(fight.nearest_friend_no_summon(&g, FIRST_MONSTER_ID), Some(FIRST_MONSTER_ID - 1));
    }

    #[test]
    fn the_cell_around_nearest_to_the_end_is_the_free_neighbour_that_gets_closer() {
        let (g, fight) = started();
        let step = next_to(&g, 300);
        let end = next_to(&g, step);
        assert_eq!(fight.nearest_cell_around_ga(&g, 300, end, &[]), step);
    }

    #[test]
    fn a_tie_keeps_the_first_direction_from_a_to_h() {
        let (g, fight) = started();
        assert_eq!(fight.nearest_cell_around_ga(&g, 300, 300, &[]), next_to(&g, 300));
    }

    #[test]
    fn a_living_fighter_on_the_neighbour_blocks_it_and_a_dead_one_does_not() {
        let (g, mut fight) = started();
        let step = next_to(&g, 300);
        let end = next_to(&g, step);
        set_cell(&mut fight, FIRST_MONSTER_ID - 1, step);
        assert_ne!(fight.nearest_cell_around_ga(&g, 300, end, &[]), step);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        assert_eq!(fight.nearest_cell_around_ga(&g, 300, end, &[]), step);
    }

    #[test]
    fn a_forbidden_cell_is_skipped_and_no_free_neighbour_gives_minus_one() {
        let (g, fight) = started();
        let step = next_to(&g, 300);
        let end = next_to(&g, step);
        assert_ne!(fight.nearest_cell_around_ga(&g, 300, end, &[step]), step);
        let all: Vec<i32> = (0..8u8).map(|d| g.neighbor(300, d, true)).filter(|&c| c >= 0).collect();
        assert_eq!(fight.nearest_cell_around_ga(&g, 300, end, &all), -1);
    }

    #[test]
    fn a_summon_is_a_friend_only_for_a_summon_and_the_nearest_counts_whatever_it_is() {
        let (g, mut fight) = started();
        // A summon of the monsters' team, on the neighbour cell of the first monster: the nearest ally of all.
        let mut summon = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID).unwrap().clone();
        summon.id = FIRST_MONSTER_ID - 2;
        summon.cell = next_to(&g, 300);
        summon.summoner = Some(FIRST_MONSTER_ID);
        fight.fighters.push(summon);
        set_cell(&mut fight, FIRST_MONSTER_ID, 300);
        // A plain monster requester does not get its own summon as a friend; it gets the next living ally.
        assert_ne!(fight.nearest_friend(&g, FIRST_MONSTER_ID), Some(FIRST_MONSTER_ID - 2));
        // A summon requester does, because a summon counts as a friend for a summon.
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().summoner = Some(FIRST_MONSTER_ID);
        set_cell(&mut fight, FIRST_MONSTER_ID - 1, 300);
        set_cell(&mut fight, FIRST_MONSTER_ID, 10);
        assert_eq!(fight.nearest_friend(&g, FIRST_MONSTER_ID - 1), Some(FIRST_MONSTER_ID - 2));
    }

    #[test]
    fn a_summon_is_never_a_friend_for_this_ai() {
        let (g, mut fight) = started();
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().summoner = Some(FIRST_MONSTER_ID);
        assert_eq!(fight.nearest_friend_no_summon(&g, FIRST_MONSTER_ID), None);
    }

    #[test]
    fn a_dead_ally_is_skipped_and_the_fighter_is_not_its_own_friend() {
        let (g, mut fight) = started();
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        assert_eq!(fight.nearest_friend_no_summon(&g, FIRST_MONSTER_ID), None);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 60);
        assert_eq!(fight.nearest_friend_no_summon(&g, FIRST_MONSTER_ID), Some(FIRST_MONSTER_ID - 1));
    }

    #[test]
    fn the_character_has_no_friend_among_the_monsters_and_an_unknown_id_has_none() {
        let (_g, fight) = started();
        let g = grid();
        assert_eq!(fight.nearest_friend_no_summon(&g, 1), None);
        assert_eq!(fight.nearest_friend_no_summon(&g, 424242), None);
    }

    #[test]
    fn a_monster_steps_away_from_its_foe_and_never_further_than_its_mp() {
        let (g, mut fight) = started();
        set_cell(&mut fight, FIRST_MONSTER_ID, 300);
        set_cell(&mut fight, 1, next_to(&g, 300));
        let before = g.distance(300, fight.cell_of(1));
        let walk = fight.far_from_foes(&g, FIRST_MONSTER_ID);
        assert!(!walk.is_empty() && walk.len() <= 3, "walk {walk:?}");
        let last = *walk.last().unwrap();
        assert!(g.distance(last, fight.cell_of(1)) > before);
        assert!(!walk.contains(&fight.cell_of(1)));
    }

    #[test]
    fn a_monster_without_foes_or_without_mp_does_not_walk() {
        let (g, mut fight) = started();
        // The character is the only foe of the second monster's team; with it dead there is none left.
        set_life(&mut fight, 1, 0);
        assert!(fight.far_from_foes(&g, FIRST_MONSTER_ID).is_empty());
        set_life(&mut fight, 1, 50);
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().mp = 0;
        assert!(fight.far_from_foes(&g, FIRST_MONSTER_ID).is_empty());
    }

    #[test]
    fn the_walk_cells_are_walkable_and_free_of_the_other_fighters() {
        let (g, mut fight) = started();
        set_cell(&mut fight, FIRST_MONSTER_ID, 300);
        set_cell(&mut fight, 1, next_to(&g, 300));
        let walk = fight.far_from_foes(&g, FIRST_MONSTER_ID);
        // Every cell on the walk is walkable and free of the other fighters.
        for c in &walk {
            assert!(g.walkable(*c, true));
            assert!(fight.fighters.iter().all(|f| f.id == FIRST_MONSTER_ID || f.cell != *c));
        }
    }

    /// The first walkable cell at exactly `d` from `from`, in cell order.
    fn cell_at(g: &Grid, from: i32, d: i32) -> i32 {
        (0..510).find(|&c| g.walkable(c, true) && g.distance(c, from) == d).unwrap()
    }

    #[test]
    fn a_monster_walks_towards_a_far_goal_and_spends_its_mp() {
        let (g, mut fight) = started();
        set_cell(&mut fight, FIRST_MONSTER_ID, 300);
        set_cell(&mut fight, 1, cell_at(&g, 300, 6));
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().mp = 3;
        let mut out = Vec::new();
        assert!(fight.move_near(&g, FIRST_MONSTER_ID, 1, 1, &mut out));
        let me = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID).unwrap();
        assert_eq!(me.mp, 0);
        assert!(g.distance(me.cell, fight.cell_of(1)) < 6);
        assert!(!out.is_empty());
    }

    #[test]
    fn a_monster_stops_on_the_first_cell_next_to_a_reachable_goal() {
        let (g, mut fight) = started();
        set_cell(&mut fight, FIRST_MONSTER_ID, 300);
        set_cell(&mut fight, 1, cell_at(&g, 300, 3));
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().mp = 10;
        let mut out = Vec::new();
        assert!(fight.move_near(&g, FIRST_MONSTER_ID, 1, 1, &mut out));
        let me = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID).unwrap();
        assert_eq!(g.distance(me.cell, fight.cell_of(1)), 1);
        assert!(me.mp > 0, "it stopped next to the goal with MP to spare");
    }

    #[test]
    fn a_monster_next_to_its_goal_or_without_mp_does_not_walk() {
        let (g, mut fight) = started();
        set_cell(&mut fight, FIRST_MONSTER_ID, 300);
        set_cell(&mut fight, 1, next_to(&g, 300));
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().mp = 3;
        let mut out = Vec::new();
        assert!(!fight.move_near(&g, FIRST_MONSTER_ID, 1, 1, &mut out));
        set_cell(&mut fight, 1, cell_at(&g, 300, 4));
        fight.fighters.iter_mut().find(|f| f.id == FIRST_MONSTER_ID).unwrap().mp = 0;
        assert!(!fight.move_near(&g, FIRST_MONSTER_ID, 1, 1, &mut out));
        assert_eq!(fight.cell_of(FIRST_MONSTER_ID), 300);
        assert!(out.is_empty());
    }

    #[test]
    fn the_foes_come_lowest_life_first_and_the_dead_and_the_allies_are_left_out() {
        let (_g, mut fight) = started();
        set_life(&mut fight, 1, 50);
        let foes = fight.foes_low_life_first(FIRST_MONSTER_ID);
        assert!(foes.contains(&1), "the character is a foe of the monster");
        assert!(!foes.contains(&FIRST_MONSTER_ID));
        // the order of the list is the map order of the game, checked in the test of section 56 below
        set_life(&mut fight, 1, 0);
        assert!(!fight.foes_low_life_first(FIRST_MONSTER_ID).contains(&1));
    }

    #[test]
    fn hash_bucket_order_walks_the_buckets_then_the_insertion_order() {
        // -2000 is in bucket 15 and -2001 in bucket 0 of a 16-bucket table, whatever the insertion order
        assert_eq!(hash_bucket_order(&[-2000, -2001]), vec![1, 0]);
        assert_eq!(hash_bucket_order(&[-2001, -2000]), vec![0, 1]);
        // 1 and 17 share bucket 1: the one inserted first is walked first
        assert_eq!(hash_bucket_order(&[17, 1, 2]), vec![0, 1, 2]);
        assert_eq!(hash_bucket_order(&[1, 17, 2]), vec![0, 1, 2]);
        assert_eq!(hash_bucket_order(&[2, 17, 1]), vec![1, 2, 0]);
        // 13 entries make a 32-bucket table: 0 then 16 (buckets 0 and 16), the rest after 12 by bucket
        let keys = [16, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 0];
        let order = hash_bucket_order(&keys);
        assert_eq!(order[0], 12, "key 0 is in bucket 0");
        assert_eq!(order[12], 0, "key 16 is in bucket 16, the last");
        assert!(hash_bucket_order(&[]).is_empty());
    }

    #[test]
    fn the_low_life_helper_picks_by_life_and_returns_the_map_order_of_the_game() {
        let (_g, mut fight) = started();
        // the two monsters are the foes of the character: MONSTER (-2000) at 10 life, the ally (-2001) at 30
        let ally = FIRST_MONSTER_ID - 1;
        set_life(&mut fight, MONSTER, 10);
        set_life(&mut fight, ally, 30);
        // the walk picks -2000 first (less life), but the map hands out -2001 first (bucket 0 before bucket 15)
        assert_eq!(fight.foes_low_life_first(1), vec![ally, MONSTER]);
        // equal life: the first in the walk of the map wins the pick; the walk is by bucket too
        set_life(&mut fight, ally, 10);
        assert_eq!(fight.foes_low_life_first(1), vec![ally, MONSTER]);
    }

    /// The healer of the heal tests: monster `MONSTER` with a heal of 10 (2 AP, range 0 to 3), 60 life.
    fn healing_monster(fight: &mut Fight) -> SpellTable {
        let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        f.spells = vec![(9, 1)];
        f.life = 60;
        f.max_life = 60;
        SpellTable::parse("9:1:2:0:3:0:108,10,10,0,100,0d0+0\n").unwrap().with_types("9:3\n").unwrap()
    }

    #[test]
    fn the_heal_goes_to_the_hurt_ally_with_the_lowest_share_first() {
        let (g, mut fight) = started();
        let table = healing_monster(&mut fight);
        let mut low = fight.fighters.iter().find(|f| f.id == FIRST_MONSTER_ID - 1).unwrap().clone();
        low.id = FIRST_MONSTER_ID - 7;
        fight.fighters.push(low);
        for f in fight.fighters.iter_mut().filter(|f| f.team == 1 && f.id != MONSTER) {
            f.max_life = 60;
        }
        set_cell(&mut fight, FIRST_MONSTER_ID - 1, g.neighbor(300, 5, true));
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 30); // half of its life
        set_cell(&mut fight, FIRST_MONSTER_ID - 7, next_to(&g, 300));
        set_life(&mut fight, FIRST_MONSTER_ID - 7, 12); // a fifth of its life
        set_cell(&mut fight, MONSTER, 300);
        let mut out = Vec::new();
        assert!(fight.heal_if_possible(&g, &table, MONSTER, false, 95, 1, &mut out));
        assert_eq!(life_of(&fight, FIRST_MONSTER_ID - 7), 22, "the lowest share is healed by 10");
        assert_eq!(life_of(&fight, FIRST_MONSTER_ID - 1), 30, "the other ally is left alone");
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().ap, 4, "2 AP paid");
    }

    #[test]
    fn a_monster_heal_that_fails_sends_302_and_heals_nothing() {
        let (g, mut fight) = started();
        let table = healing_monster(&mut fight);
        let table = table.with_criticals("9:1:0:1:0:0:-:-:-\n").unwrap();
        set_life(&mut fight, MONSTER, 50);
        let mut out = Vec::new();
        assert!(fight.heal_if_possible(&g, &table, MONSTER, true, 95, 1, &mut out));
        assert_eq!(life_of(&fight, MONSTER), 50, "the failure heals nobody");
        assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 302, .. })), "GA;302");
    }

    #[test]
    fn a_monster_heals_itself_only_under_the_limit_and_not_above_95_percent() {
        let (g, mut fight) = started();
        let table = healing_monster(&mut fight);
        set_life(&mut fight, MONSTER, 50);
        let mut out = Vec::new();
        assert!(fight.heal_if_possible(&g, &table, MONSTER, true, 95, 1, &mut out));
        assert_eq!(life_of(&fight, MONSTER), 60, "healed, and capped at its maximum life");
        set_life(&mut fight, MONSTER, 58); // 96 percent: over the 95 limit
        assert!(!fight.heal_if_possible(&g, &table, MONSTER, true, 95, 1, &mut out));
        assert_eq!(life_of(&fight, MONSTER), 58);
    }

    #[test]
    fn an_ally_above_the_limit_or_a_monster_without_a_heal_spell_is_not_healed() {
        let (g, mut fight) = started();
        let table = healing_monster(&mut fight);
        set_cell(&mut fight, FIRST_MONSTER_ID - 1, next_to(&g, 300));
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 30);
        for f in fight.fighters.iter_mut().filter(|f| f.id == FIRST_MONSTER_ID - 1) {
            f.max_life = 60;
        }
        set_cell(&mut fight, MONSTER, 300);
        let mut out = Vec::new();
        // 30 of 60 is 50 percent: not under a limit of 40
        assert!(!fight.heal_if_possible(&g, &table, MONSTER, false, 40, 1, &mut out));
        assert_eq!(life_of(&fight, FIRST_MONSTER_ID - 1), 30);
        // no heal spell at all
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells.clear();
        assert!(!fight.heal_if_possible(&g, &table, MONSTER, false, 95, 1, &mut out));
        assert!(out.is_empty());
    }

    #[test]
    fn a_monster_without_a_summon_count_does_not_summon() {
        let (g, mut fight) = started();
        let table = summoning_monster(&mut fight, 2);
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().stats = FightStats::default();
        fight.pass(1, &g, &table);
        assert!(fight.fighters.iter().all(|f| f.summoner.is_none()), "no 182: no summon");
        assert_eq!(fight.summon_limit(1), 1, "a character has 1 as base");
    }

    /// The members of the range-0 tests: the two monsters are IA 2 with the spell 7 (an attack of range 0).
    fn range_zero_fight() -> (Grid, Fight, SpellTable) {
        let g = grid();
        let mut members = members();
        for m in &mut members {
            m.2.spells = vec![(7, 1)];
            m.2.ia = 2;
        }
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members, &cells()).unwrap();
        fight.set_ready(1, true);
        let table = SpellTable::parse("7:1:3:0:0:0:100,4,4\n").unwrap().with_types("7:0\n").unwrap();
        (g, fight, table)
    }

    #[test]
    fn a_range_zero_attack_on_a_next_foe_is_launched_from_the_monster_cell() {
        let (g, mut fight, table) = range_zero_fight();
        let next = g.neighbor(200, 3, true);
        set_cell(&mut fight, MONSTER, next);
        set_mp_ap(&mut fight, MONSTER, 3, 6);
        let level = table.level(7, 1).unwrap();
        assert_eq!(fight.attack_cell(&g, MONSTER, 1, 7, level), Some(next), "from its own cell, not the foe's");
        let items = fight.ia2_reach_items(&g, &table, MONSTER);
        assert!(items.contains(&Ia1Item::Cast { goal: 1, spell: 7, level: 1 }));
        let mut out = Vec::new();
        assert!(fight.ia1_do(&g, &table, MONSTER, Ia1Item::Cast { goal: 1, spell: 7, level: 1 }, 1, &mut out));
        assert!(!out.is_empty(), "the launch is sent");
    }

    #[test]
    fn a_range_zero_attack_is_never_launched_at_a_foe_two_cells_away() {
        let (g, mut fight, table) = range_zero_fight();
        let far = free_cell_at(&g, &fight, 200, 2);
        set_cell(&mut fight, MONSTER, far);
        set_mp_ap(&mut fight, MONSTER, 3, 6);
        let level = table.level(7, 1).unwrap();
        assert_eq!(fight.attack_cell(&g, MONSTER, 1, 7, level), None);
        assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 7, level: 1 }));
    }

    #[test]
    fn a_range_zero_attack_without_ap_is_not_in_the_list() {
        let (g, mut fight, table) = range_zero_fight();
        let next = g.neighbor(200, 3, true);
        set_cell(&mut fight, MONSTER, next);
        set_mp_ap(&mut fight, MONSTER, 3, 0);
        assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 7, level: 1 }));
    }

    /// A fight of the two IA 2 monsters with the spell `spell` (level 1, type 0) of the table `text`, the hero on 200.
    fn spell_fight(spell: u32, text: &str, targets: Option<&str>) -> (Grid, Fight, SpellTable) {
        let g = grid();
        let mut members = members();
        for m in &mut members {
            m.2.spells = vec![(spell, 1)];
            m.2.ia = 2;
        }
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members, &cells()).unwrap();
        fight.set_ready(1, true);
        let mut table = SpellTable::parse(text).unwrap().with_types(&format!("{spell}:0\n")).unwrap();
        if let Some(t) = targets {
            table = table.with_targets(t).unwrap();
        }
        (g, fight, table)
    }

    #[test]
    fn a_line_spell_on_a_foe_out_of_walking_reach_is_listed_and_launched_from_the_foe_cell() {
        let (g, mut fight, table) = spell_fight(8, "8:1:3:1:3:0:6,1,1\n", None);
        let two_away = along(&g, 200, 3, 2);
        set_cell(&mut fight, MONSTER, two_away);
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
        let mut out = Vec::new();
        let item = Ia1Item::Cast { goal: 1, spell: 8, level: 1 };
        assert!(fight.ia1_do(&g, &table, MONSTER, item, 1, &mut out));
        assert!(!out.is_empty(), "the launch is sent");
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().ap, 3, "the AP is spent");
    }

    #[test]
    fn a_line_spell_is_not_listed_while_the_foe_is_within_walking_reach() {
        let (g, mut fight, table) = spell_fight(8, "8:1:3:1:3:0:6,1,1\n", None);
        set_cell(&mut fight, MONSTER, along(&g, 200, 3, 2));
        set_mp_ap(&mut fight, MONSTER, 2, 6);
        assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
    }

    #[test]
    fn a_line_spell_off_the_diagonals_is_not_listed() {
        let (g, mut fight, table) = spell_fight(8, "8:1:3:1:3:0:6,1,1\n", None);
        let off = g.neighbor(along(&g, 200, 1, 2), 3, true);
        assert!(sight::straight_direction(&g, off, 200).is_none(), "the test cell is off the diagonals");
        set_cell(&mut fight, MONSTER, off);
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
    }

    #[test]
    fn a_teleport_is_listed_on_the_cell_next_to_the_foe_and_lands_there() {
        let (g, mut fight, table) = spell_fight(9, "9:1:3:0:4:0:4,1,1\n", None);
        let next_to_foe = along(&g, 200, 3, 1);
        set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        let item = Ia1Item::TeleportCast { goal: 1, spell: 9, level: 1, cell: next_to_foe };
        assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&item));
        let mut out = Vec::new();
        assert!(fight.ia1_do(&g, &table, MONSTER, item, 1, &mut out));
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().cell, next_to_foe);
    }

    #[test]
    fn a_teleport_with_a_minimum_range_is_listed_on_its_landing_cell() {
        // minimum range 3, maximum 4: the landing cell is two steps from the monster, under the minimum (spec 44 §70)
        let (g, mut fight, table) = spell_fight(9, "9:1:3:3:4:0:4,1,1\n", None);
        let next_to_foe = along(&g, 200, 3, 1);
        set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        let item = Ia1Item::TeleportCast { goal: 1, spell: 9, level: 1, cell: next_to_foe };
        assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&item));
        let mut out = Vec::new();
        assert!(fight.ia1_do(&g, &table, MONSTER, item, 1, &mut out));
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().cell, next_to_foe);
    }

    #[test]
    fn the_teleport_landing_is_the_last_free_cell_among_the_first_reach_cells() {
        // the monster is three cells from the hero and the reach is two: the path's first two cells are the ones looked at,
        // so the landing is the cell next to the hero, not the first cell (spec 44 §70, with `a < dist`)
        let (g, mut fight, _table) = spell_fight(9, "9:1:3:0:2:0:4,1,1\n", None);
        set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
        assert_eq!(fight.tp_cell(&g, MONSTER, 1, 2), Some(along(&g, 200, 3, 1)));
    }

    #[test]
    fn a_line_spell_is_not_listed_when_the_monster_can_walk_next_to_the_foe() {
        // two cells from the hero, path of two steps and PM 1: the game's is 1, not above the PM (spec 44 §70)
        let (g, mut fight, table) = spell_fight(8, "8:1:3:1:3:0:6,1,1\n", None);
        set_cell(&mut fight, MONSTER, along(&g, 200, 3, 2));
        set_mp_ap(&mut fight, MONSTER, 1, 6);
        assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
    }

    #[test]
    fn the_middle_of_a_heal_jet_is_the_games_middle_of_the_dice() {
        // 2d6+0: the game's middle is 3 per die, 6 (not the mean of 2 and 12, 7); 1d5+6 is 9 either way
        let dice = |count, faces, add| Some(spells::Dice { count, faces, add });
        let two_d6 = spells::Effect { dice: dice(2, 6, 0), ..spells::Effect::new(108, 2, 12) };
        assert_eq!(heal_influence(&[two_d6]), 600);
        let one_d5 = spells::Effect { dice: dice(1, 5, 6), ..spells::Effect::new(108, 7, 11) };
        assert_eq!(heal_influence(&[one_d5]), 900);
    }

    #[test]
    fn a_teleport_is_not_refused_for_the_sight_of_the_monster() {
        // the level needs sight and the hero stands between the monster and the landing cell, so the sight is blocked
        // (checked first); the game's teleport has no sight test, so the landing is listed and taken (spec 44, R9-OURS)
        let (g, mut fight, table) = spell_fight(9, "9:1:3:0:4:1:4,1,1\n", None);
        let (monster_cell, landing) = (along(&g, 200, 3, 3), along(&g, 200, 3, 1));
        set_cell(&mut fight, 1, along(&g, 200, 3, 2));
        set_cell(&mut fight, MONSTER, monster_cell);
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        assert!(!fight.sight_clear_from(&g, MONSTER, monster_cell, landing), "the hero blocks the sight");
        let item = Ia1Item::TeleportCast { goal: 1, spell: 9, level: 1, cell: landing };
        let mut out = Vec::new();
        assert!(fight.ia1_do(&g, &table, MONSTER, item, 1, &mut out));
        assert_eq!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().cell, landing);
    }

    #[test]
    fn a_teleport_is_not_listed_for_a_foe_next_to_the_monster() {
        let (g, mut fight, table) = spell_fight(9, "9:1:3:0:4:0:4,1,1\n", None);
        set_cell(&mut fight, MONSTER, along(&g, 200, 3, 1));
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        assert!(!fight.ia2_reach_items(&g, &table, MONSTER).iter().any(|i| matches!(i, Ia1Item::TeleportCast { .. })));
    }

    #[test]
    fn a_monster_does_not_choose_a_line_only_spell_off_a_diagonal() {
        let (g, mut fight, table) = spell_fight(8, "8:1:3:1:3:0:-\n", Some("8:1:-:-:1:0:0:0:0:0\n"));
        let off = g.neighbor(along(&g, 200, 1, 2), 3, true);
        assert!(sight::straight_direction(&g, off, 200).is_none());
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        set_cell(&mut fight, MONSTER, off);
        assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
        set_cell(&mut fight, MONSTER, along(&g, 200, 3, 2));
        assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&Ia1Item::Cast { goal: 1, spell: 8, level: 1 }));
    }

    #[test]
    fn a_monster_does_not_choose_spell_67_without_the_sight_from_its_neighbour() {
        let (mut g, mut fight, table) = spell_fight(67, "67:1:3:1:3:0:-\n", None);
        for c in &mut g.cells {
            c.free_sight = true;
        }
        // the monster three cells away; its neighbour towards the hero is two cells away, and the cell next to the hero
        // blocks the sight from there
        let three_away = along(&g, 200, 3, 3);
        let blocked = along(&g, 200, 3, 1);
        set_cell(&mut fight, MONSTER, three_away);
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        let item = Ia1Item::Cast { goal: 1, spell: 67, level: 1 };
        assert!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&item), "the sight is open: listed");
        g.cells[blocked as usize].free_sight = false;
        assert!(!fight.ia2_reach_items(&g, &table, MONSTER).contains(&item), "the sight is blocked: not listed");
    }

    /// `get_influence` of the effects of one line of the table (spell 7, level 1).
    fn influence_of(effects: &str) -> i64 {
        let table = SpellTable::parse(&format!("7:1:3:1:1:0:{effects}\n")).unwrap();
        get_influence(&table.level(7, 1).unwrap().effects)
    }

    #[test]
    fn get_influence_counts_each_branch_of_the_game() {
        // the jet 2d5+1 has a middle of 7 ((1 + 5) / 2 * 2 + 1) and a maximum of 11 (2 * 5 + 1)
        assert_eq!(influence_of("91,4,4,0,100,2d5+1"), 500 * 7, "91 to 100: 500 times the middle");
        assert_eq!(influence_of("101,4,4,0,100,2d5+1"), 1000 * 11, "101: 1000 times the maximum");
        assert_eq!(influence_of("168,4,4,0,100,2d5+1"), 1500 * 11, "168: 1500 times the maximum");
        assert_eq!(influence_of("950,4,4,0,100,0d0+0"), 2500, "950: 2500 whatever the jet");
        assert_eq!(influence_of("1,4,4,0,100,2d5+1"), 7, "any other id: the middle");
        assert_eq!(influence_of("91,4,4,0,100,0d0+0"), 0, "a jet of 0d0+0 gives no influence");
    }

    #[test]
    fn get_buff_spell_takes_the_most_influence_keeps_the_first_of_equals_and_takes_a_negative_alone() {
        let (g, mut fight) = started();
        // 132 is +2000 and 150 is -2000, both fixed; spell 11 needs 99 AP and can never be cast here
        let table = SpellTable::parse(
            "9:1:2:0:1:0:132,1,1,0,100,0d0+0\n10:1:2:0:1:0:150,1,1,0,100,0d0+0\n11:1:99:0:1:0:132,1,1,0,100,0d0+0\n12:1:2:0:1:0:132,1,1,0,100,0d0+0\n",
        )
        .unwrap()
        .with_types("9:1\n10:1\n11:1\n12:1\n")
        .unwrap();
        let near = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, near);
        let mut pick = |spells: Vec<(u32, u8)>| {
            fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().spells = spells;
            let fight = &fight;
            fight.get_buff_spell(&g, &table, MONSTER, 1)
        };
        assert_eq!(pick(vec![(10, 1), (9, 1)]), Some((9, 1)), "the +2000 beats the -2000");
        assert_eq!(pick(vec![(9, 1), (12, 1)]), Some((9, 1)), "equal influences: the first in the list");
        assert_eq!(
            pick(vec![(11, 1), (10, 1)]),
            Some((10, 1)),
            "a spell with no AP is skipped, the -2000 is still chosen"
        );
        assert_eq!(pick(vec![(10, 1)]), Some((10, 1)), "a negative influence is chosen when it is the only one");
    }

    #[test]
    fn best_spell_for_target_keeps_the_outer_spell_of_a_pair_as_the_game_does() {
        let (g, mut fight) = started();
        // 91 gives 500 times the middle: "1d4+0" has a middle of 2 (1000, spell 8), "2d5+1" a middle of 7 (3500, spell 7)
        let table = SpellTable::parse(
            "7:1:3:0:1:0:91,4,4,0,100,2d5+1\n8:1:3:0:1:0:91,4,4,0,100,1d4+0\n9:1:3:0:1:0:91,4,4,0,100,0d0+0\n",
        )
        .unwrap()
        .with_types("7:0\n8:0\n9:0\n")
        .unwrap();
        let near = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, near);
        let hero_cell = fight.cell_of(1);
        let best = |list: &[(u32, u8)]| fight.best_spell_for_target(&g, &table, MONSTER, hero_cell, list);
        assert_eq!(best(&[(7, 1)]), Some((7, 1)), "one spell: that spell");
        assert_eq!(best(&[(9, 1)]), None, "no influence: no spell");
        // 8 then 7 is the best pair (1000 + 3500 in 6 AP), but the outer spell of the first pair that sets the maximum is 8
        assert_eq!(best(&[(8, 1), (7, 1)]), Some((8, 1)), "the game returns the outer spell of the pair");
    }

    #[test]
    fn spell_67_checks_only_the_neighbour_sight_even_when_its_table_asks_for_sight() {
        // the monster three cells away; the cell two away (its neighbour towards the hero) blocks the common sight of
        // the spell 8, but not the neighbour sight of the spell 67 (which only looks at the cell next to the hero)
        for (spell, listed) in [(67u32, true), (8u32, false)] {
            let (mut g, mut fight, table) = spell_fight(spell, &format!("{spell}:1:3:1:3:1:-\n"), None);
            for c in &mut g.cells {
                c.free_sight = true;
            }
            let blocked = along(&g, 200, 3, 2);
            g.cells[blocked as usize].free_sight = false;
            set_cell(&mut fight, MONSTER, along(&g, 200, 3, 3));
            set_mp_ap(&mut fight, MONSTER, 0, 6);
            let item = Ia1Item::Cast { goal: 1, spell, level: 1 };
            assert_eq!(fight.ia2_reach_items(&g, &table, MONSTER).contains(&item), listed, "spell {spell}");
        }
    }

    /// Puts a clone of fighter `from` on `cell` with a new id: the fight-level tests need more bodies than the fixture has.
    fn add_clone(fight: &mut Fight, from: i64, id: i64, cell: i32) {
        let mut f = fight.fighters.iter().find(|f| f.id == from).unwrap().clone();
        f.id = id;
        f.cell = cell;
        fight.fighters.push(f);
    }

    #[test]
    fn the_enemies_on_the_four_diagonals_come_in_order_and_null_when_none_or_four() {
        // spec 44 §75: b, d, f, h in that order; allies, dead fighters and the others are not listed
        let (g, mut fight) = started();
        let centre = 200;
        let (b, d, f, h) = (
            g.neighbor(centre, 1, false),
            g.neighbor(centre, 3, false),
            g.neighbor(centre, 5, false),
            g.neighbor(centre, 7, false),
        );
        let team = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().team;
        let ally = MONSTER - 1;
        assert_eq!(fight.fighters.iter().find(|f| f.id == ally).unwrap().team, team, "the test needs an ally");
        set_cell(&mut fight, MONSTER, centre);
        set_cell(&mut fight, 1, h);
        set_cell(&mut fight, ally, f);
        add_clone(&mut fight, 1, 400, 1); // a foe away from the centre: must not show up
        assert_eq!(fight.enemy_fighter_around(&g, centre, team, false), Some(vec![1]));
        assert_eq!(fight.enemy_fighter_around(&g, centre, team, true), Some(vec![1]));
        set_life(&mut fight, 1, 0);
        assert_eq!(fight.enemy_fighter_around(&g, centre, team, false), Some(vec![]));
        assert_eq!(fight.enemy_fighter_around(&g, centre, team, true), None, "empty is null with the flag");
        // four foes on the four diagonals: null with the flag, the four without it
        set_life(&mut fight, 1, 50);
        for (k, cell) in [b, d, f, h].into_iter().enumerate() {
            add_clone(&mut fight, 1, 100 + k as i64, cell);
            fight.fighters.last_mut().unwrap().team = 0;
        }
        let four = fight.enemy_fighter_around(&g, centre, team, false).unwrap();
        assert_eq!(four.len(), 4, "the four foes are all listed");
        assert_eq!(fight.enemy_fighter_around(&g, centre, team, true), None, "four foes is null with the flag");
    }

    #[test]
    fn the_monster_cell_search_does_not_find_a_carried_fighter_on_its_carriers_cell() {
        // the hero (1) carries the monster on its own cell: the monster is not found there as a foe, and the hero, the
        // carrier, is found for the monster's team (spec 47 §27, rule 3)
        let (g, mut fight) = started();
        let near = next_to(&g, 200);
        let team = fight.fighters.iter().find(|f| f.id == 1).unwrap().team;
        set_cell(&mut fight, MONSTER, 200);
        link_carry(&mut fight, 1, MONSTER);
        assert_eq!(fight.enemy_fighter_around(&g, near, team, false), Some(vec![]));
        assert_eq!(fight.enemy_fighter_around(&g, near, team, true), None);
        let monster_team = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().team;
        assert_eq!(
            fight.enemy_fighter_around(&g, near, monster_team, false),
            Some(vec![1]),
            "the carrier is the one found on its cell"
        );
    }

    #[test]
    fn move_autour_walks_round_the_target_on_its_mp_and_not_when_next_to_it() {
        let (g, mut fight) = started();
        let hero_cell = fight.cell_of(1);
        let away = along(&g, hero_cell, 3, 3);
        set_cell(&mut fight, MONSTER, away);
        set_mp_ap(&mut fight, MONSTER, 10, 6);
        let mut out = Vec::new();
        assert!(fight.move_autour(&g, MONSTER, 1, 1, &mut out), "the monster has a way round the hero");
        let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert!(is_next_to(&g, m.cell, hero_cell), "it stops next to the hero");
        assert_eq!(m.mp, 8, "two steps spent, the walk to the nearest cell round the hero");

        // with 1 MP it walks only one step and stays out of reach
        set_cell(&mut fight, MONSTER, away);
        set_mp_ap(&mut fight, MONSTER, 1, 6);
        assert!(fight.move_autour(&g, MONSTER, 1, 2, &mut out));
        let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert_eq!(m.mp, 0);
        assert!(!is_next_to(&g, m.cell, hero_cell));
        assert_eq!(g.distance(m.cell, hero_cell), 2, "one step from three away");

        // no MP: nothing
        set_cell(&mut fight, MONSTER, away);
        set_mp_ap(&mut fight, MONSTER, 0, 6);
        assert!(!fight.move_autour(&g, MONSTER, 1, 3, &mut out));
        assert_eq!(fight.cell_of(MONSTER), away);

        // next to the target: nothing
        let near = next_to(&g, hero_cell);
        set_cell(&mut fight, MONSTER, near);
        set_mp_ap(&mut fight, MONSTER, 5, 6);
        assert!(!fight.move_autour(&g, MONSTER, 1, 4, &mut out));
        assert_eq!(fight.cell_of(MONSTER), near);
    }

    #[test]
    fn move_autour_falls_back_to_a_foe_when_no_free_cell_is_round_the_target() {
        // the hero has its four diagonals taken by allies of the monster: the monster walks to the other foe instead
        let (g, mut fight) = started();
        let hero_cell = fight.cell_of(1);
        let team = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().team;
        for (k, d) in [1u8, 3, 5, 7].into_iter().enumerate() {
            add_clone(&mut fight, MONSTER, 200 + k as i64, g.neighbor(hero_cell, d, false));
        }
        let other = g.neighbor(g.neighbor(hero_cell, 1, false), 1, false);
        let other = g.neighbor(other, 3, false);
        add_clone(&mut fight, 1, 300, other);
        fight.fighters.last_mut().unwrap().team = if team == 0 { 1 } else { 0 };
        let start = along(&g, hero_cell, 5, 3);
        set_cell(&mut fight, MONSTER, start);
        set_mp_ap(&mut fight, MONSTER, 10, 6);
        let mut out = Vec::new();
        assert!(fight.move_autour(&g, MONSTER, 1, 5, &mut out), "it walks to a cell round the other foe");
        assert_ne!(fight.cell_of(MONSTER), start);
        assert!(fight.fighters.iter().find(|f| f.id == MONSTER).unwrap().mp < 10);
    }

    #[test]
    fn next_to_is_true_only_on_the_four_diagonals() {
        let g = grid();
        let c = 200;
        for d in [1u8, 3, 5, 7] {
            assert!(is_next_to(&g, c, g.neighbor(c, d, false)), "direction {d}");
        }
        assert!(!is_next_to(&g, c, c + 1), "a straight neighbour is not next to");
        assert!(!is_next_to(&g, c, g.neighbor(c, 1, false) + 1));
    }

    /// The launch table of the Chafer tests: spell 7, a damage spell of 3 AP at range 1 whose effect has a dice (so its
    /// influence is not 0), with `per_target` launches per target.
    fn chafer_table(per_target: u32) -> SpellTable {
        SpellTable::parse("7:1:3:1:1:0:100,4,4,0,100,1d1+0\n")
            .unwrap()
            .with_types("7:0\n")
            .unwrap()
            .with_targets(&format!("7:1:-:-:0:0:0:{per_target}:0:0\n"))
            .unwrap()
    }

    /// A started fight where `MONSTER` is a Chafer (IA 100) with spell 7 and `ap` AP, and the other monster is dead, so the
    /// Chafer has no friend. The hero stays on its cell 200.
    fn chafer_fight(per_target: u32, ap: i64) -> (Grid, Fight, SpellTable) {
        let (g, mut fight) = started();
        let table = chafer_table(per_target);
        let ally = MONSTER - 1;
        set_life(&mut fight, ally, 0);
        let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
        m.ia = CHAFER_IA;
        m.spells = vec![(7, 1)];
        m.max_ap = ap;
        set_mp_ap(&mut fight, MONSTER, 3, ap);
        (g, fight, table)
    }

    #[test]
    fn a_chafer_next_to_its_foe_casts_on_it_and_its_turn_ends_with_its_ap() {
        let (g, mut fight, table) = chafer_fight(0, 3);
        let hero_cell = fight.cell_of(1);
        set_cell(&mut fight, MONSTER, next_to(&g, hero_cell));
        let dbg = fight.pass(1, &g, &table);
        eprintln!("DBG {:?}", dbg);
        eprintln!(
            "DBGF {:?}",
            fight
                .fighters
                .iter()
                .map(|f| (f.id, f.team, f.cell, f.life, f.ap, f.mp, f.ia, f.spells.clone()))
                .collect::<Vec<_>>()
        );
        let hero = fight.fighters.iter().find(|f| f.id == 1).unwrap();
        assert!(hero.life < 50, "the Chafer did not hit its foe next to it");
        let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert_eq!(m.ap, 0, "the one cast costs the 3 AP");
        assert_eq!(m.cell, next_to(&g, hero_cell), "it stays where it is");
    }

    #[test]
    fn a_chafer_walks_to_its_foe_on_its_mp_and_then_casts() {
        // phase 0 walks two steps (3 away from the hero, 1 from it), then phase 1 casts
        let (g, mut fight, table) = chafer_fight(0, 3);
        let hero_cell = fight.cell_of(1);
        set_cell(&mut fight, MONSTER, along(&g, hero_cell, 3, 3));
        fight.pass(1, &g, &table);
        let hero = fight.fighters.iter().find(|f| f.id == 1).unwrap();
        assert!(hero.life < 50, "the Chafer did not reach and hit its foe");
        let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert!(is_next_to(&g, m.cell, hero_cell), "it did not walk next to the hero");
        assert_eq!(m.mp, 1, "two of its three MP went to the walk");
    }

    #[test]
    fn a_chafer_with_one_launch_per_target_goes_on_to_the_other_foe_round_it() {
        // two foes next to the Chafer, 6 AP for two casts of 3: the first on one foe, then the other (spec 44 §77, per target 1)
        let (g, mut fight, table) = chafer_fight(1, 6);
        let chafer = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, chafer);
        // the hero is on the opposite diagonal of the Chafer; the other foe goes on the next one
        let other = g.neighbor(chafer, 3, false);
        add_clone(&mut fight, 1, 300, other);
        fight.pass(1, &g, &table);
        let hit = |id: i64| fight.fighters.iter().find(|f| f.id == id).unwrap().life < 50;
        assert!(hit(1) && hit(300), "both foes should be hit once: the target changes after a launch");
    }

    #[test]
    fn a_chafer_without_the_one_launch_rule_hits_the_same_foe_again() {
        // the same fight with no per-target limit: the second cast goes to the nearest foe again
        let (g, mut fight, table) = chafer_fight(0, 6);
        let chafer = next_to(&g, fight.cell_of(1));
        set_cell(&mut fight, MONSTER, chafer);
        // the hero is on the opposite diagonal of the Chafer; the other foe goes on the next one
        let other = g.neighbor(chafer, 3, false);
        add_clone(&mut fight, 1, 300, other);
        fight.pass(1, &g, &table);
        assert!(fight.fighters.iter().find(|f| f.id == 1).unwrap().life < 50);
        assert_eq!(fight.fighters.iter().find(|f| f.id == 300).unwrap().life, 50);
    }

    #[test]
    fn diagonal_steps_counts_the_steps_on_one_of_the_four_diagonals_and_is_0_off_them() {
        let g = grid();
        let a = 200;
        assert_eq!(diagonal_steps(&g, a, a), 0);
        assert_eq!(diagonal_steps(&g, a, along(&g, a, 3, 3)), 3);
        assert_eq!(diagonal_steps(&g, a, along(&g, a, 7, 2)), 2);
        // one step on b then one on d: a straight cell of the screen, on none of the four diagonals from `a`
        let off = g.neighbor(g.neighbor(a, 1, true), 3, true);
        assert_eq!(diagonal_steps(&g, a, off), 0, "not on a diagonal");
    }

    /// Whether `id` carries the invisibility buff (spec 43 R11).
    fn hidden(fight: &Fight, id: i64) -> bool {
        fight.fighters.iter().any(|f| f.id == id && is_hidden(f))
    }

    /// The invisibility packet of `actor` on `target` with `turns` (the wire value), whatever its action number.
    fn invisible(actor: i64, target: i64, turns: i64) -> ServerMessage {
        let (kind, fields) = FightAction::Invisibility { actor, target, turns }.write();
        ServerMessage::GameAction { action: None, kind, fields }
    }

    /// Whether the message `m` is the invisibility packet of `actor` on `target` with `turns`.
    fn matches_invisible(m: &ServerMessage, actor: i64, target: i64, turns: i64) -> bool {
        has_invisible(std::slice::from_ref(m), actor, target, turns)
    }

    /// Whether `out` holds the invisibility packet of `actor` on `target` with `turns`, with or without the cast number.
    fn has_invisible(out: &[ServerMessage], actor: i64, target: i64, turns: i64) -> bool {
        let want = invisible(actor, target, turns);
        out.iter().any(|m| match (m, &want) {
            (
                ServerMessage::GameAction { kind: k1, fields: f1, .. },
                ServerMessage::GameAction { kind: k2, fields: f2, .. },
            ) => k1 == k2 && f1 == f2,
            _ => false,
        })
    }

    #[test]
    fn the_invisibility_puts_its_buff_on_the_target_and_the_packet_carries_the_turns_less_one() {
        let table = SpellTable::parse("9:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(has_invisible(&out, 1, MONSTER, 1), "{out:?}");
        assert!(hidden(&fight, MONSTER));
        let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert!(m.buffs.iter().any(|b| b.effect == 150 && b.value == 0 && b.turns == 2));
    }

    #[test]
    fn an_invisibility_on_a_hidden_target_sends_nothing_and_adds_no_buff() {
        let table = SpellTable::parse("9:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 9, c1, &table, &known);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 150, .. })), "{out:?}");
        let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
        assert_eq!(m.buffs.iter().filter(|b| b.effect == 150).count(), 1, "one buff only");
    }

    #[test]
    fn an_invisibility_line_with_zero_turns_puts_nothing() {
        let table = SpellTable::parse("9:1:2:1:1:0:150,0,0,0,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 150, .. })), "{out:?}");
        assert!(!hidden(&fight, MONSTER));
    }

    #[test]
    fn the_self_invisibility_spells_hide_the_caster_for_three_turns_without_a_target() {
        for spell in [525, 546, 547, 548] {
            let table = SpellTable::parse(&format!("{spell}:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n")).unwrap();
            let known = [Starting { spell, level: 1, place: 1 }];
            let (g, mut fight) = started();
            let c1 = next_to(&g, 200);
            let out = fight.cast(1, &g, spell, c1, &table, &known);
            assert!(has_invisible(&out, 1, 1, 2), "spell {spell}: {out:?}");
            assert!(hidden(&fight, 1), "spell {spell}");
            let me = fight.fighters.iter().find(|f| f.id == 1).unwrap();
            // the caster's own buff gets the count's extra turn, as the other buffs of the caster do (spec 43 group 4)
            assert!(
                me.buffs.iter().any(|b| b.effect == 150 && b.turns == SELF_INVISIBILITY_TURNS + 1),
                "spell {spell}"
            );
        }
    }

    #[test]
    fn a_hidden_caster_shows_only_its_cell_to_everyone_with_a_common_spell_and_stays_hidden() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n9:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }, Starting { spell: 9, level: 1, place: 2 }];
        let (g, mut fight) = started();
        fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(out.contains(&ServerMessage::FighterPointed { fighter: 1, cell: 200 }), "{out:?}");
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::FightCells(_))), "no real cell: {out:?}");
        assert!(hidden(&fight, 1), "still hidden");
    }

    #[test]
    fn a_hidden_caster_that_strikes_with_the_melee_blow_shows_itself_with_its_real_cell() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n0:1:2:1:1:0:150,0,0,0,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }, Starting { spell: 0, level: 1, place: 2 }];
        let (g, mut fight) = started();
        fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        let out = fight.cast(1, &g, 0, next_to(&g, 200), &table, &known);
        assert!(has_invisible(&out, 1, 1, 0), "{out:?}");
        assert!(out.contains(&ServerMessage::FightCells(vec![(1, CellId(200))])), "{out:?}");
        assert!(!hidden(&fight, 1));
    }

    #[test]
    fn an_instant_damage_of_a_hidden_caster_shows_it_before_the_hit() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n9:1:2:1:1:0:96,4,4,0,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }, Starting { spell: 9, level: 1, place: 2 }];
        let (g, mut fight) = started();
        fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        let reveal = out.iter().position(|m| matches_invisible(m, 1, 1, 0)).expect("the reveal");
        let hit =
            out.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: 100, .. })).expect("the damage");
        assert!(reveal < hit, "{out:?}");
        assert!(!hidden(&fight, 1));
    }

    #[test]
    fn a_damage_spell_that_does_not_reveal_keeps_the_caster_hidden() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n66:1:2:1:1:0:96,4,4,0,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }, Starting { spell: 66, level: 1, place: 2 }];
        let (g, mut fight) = started();
        fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 66, c1, &table, &known);
        assert!(!has_invisible(&out, 1, 1, 0), "{out:?}");
        assert!(hidden(&fight, 1));
    }

    #[test]
    fn a_damage_over_time_does_not_show_a_hidden_caster() {
        let table = SpellTable::parse("525:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n9:1:2:1:1:0:96,4,4,0,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 525, level: 1, place: 1 }, Starting { spell: 9, level: 1, place: 2 }];
        let (g, mut fight) = started();
        fight.cast(1, &g, 525, next_to(&g, 200), &table, &known);
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        assert!(!has_invisible(&out, 1, 1, 0), "{out:?}");
        assert!(hidden(&fight, 1));
    }

    #[test]
    fn an_unbewitch_shows_a_hidden_target_before_it_acts() {
        let table = SpellTable::parse("9:1:2:1:1:0:132,0,0,0,0,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.add_buff(MONSTER, 1, 150, 0, 3, 9);
        let out = fight.cast(1, &g, 9, c1, &table, &known);
        let reveal = out.iter().position(|m| matches_invisible(m, MONSTER, MONSTER, 0)).expect("the reveal");
        let unbewitch =
            out.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: 132, .. })).expect("the unbewitch");
        assert!(reveal < unbewitch, "{out:?}");
        assert!(!hidden(&fight, MONSTER));
    }

    #[test]
    fn the_end_of_the_buff_shows_the_fighter_with_the_caster_of_the_buff_as_actor() {
        let table = SpellTable::parse("9:1:2:1:1:0:150,0,0,0,2,0,0d0+0\n").unwrap();
        let known = [Starting { spell: 9, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        fight.cast(1, &g, 9, c1, &table, &known);
        assert!(fight.end_turn_buffs(MONSTER).is_empty(), "still hidden after one turn");
        assert!(hidden(&fight, MONSTER));
        let out = fight.end_turn_buffs(MONSTER);
        assert_eq!(
            out,
            vec![
                game(None, FightAction::Invisibility { actor: 1, target: MONSTER, turns: 0 }),
                ServerMessage::FightCells(vec![(MONSTER, CellId(c1 as u16))]),
            ]
        );
        assert!(!hidden(&fight, MONSTER));
    }

    #[test]
    fn the_fight_list_of_states_shows_no_cell_for_a_hidden_fighter() {
        let (_, mut fight) = started();
        fight.add_buff(MONSTER, 1, 150, 0, 3, 9);
        let ServerMessage::FighterStates(states) = fight.states() else { panic!("the states packet") };
        let cell_of = |id: i64| {
            states.iter().find_map(|s| match s {
                FighterTurnState::Alive { id: i, cell, .. } if *i == id => Some(*cell),
                _ => None,
            })
        };
        assert_eq!(cell_of(MONSTER), Some(None), "the hidden monster has no cell");
        assert_eq!(cell_of(1), Some(Some(CellId(200))), "the character has its cell");
    }

    #[test]
    fn a_hidden_monster_that_walks_sends_no_path_and_still_loses_its_mp() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        // agility 100 against the character's 0: the tackle never draws (spec 47 §21), so the walk is the question here
        fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().stats =
            FightStats::default().with(crate::items::effect::AGILITY, 100);
        fight.add_buff(MONSTER, 1, 150, 0, 3, 9);
        let mut out = Vec::new();
        let step = g.neighbor(c1, 1, true);
        assert!(fight.walk_steps(&g, MONSTER, 1, &mut out, vec![step]));
        assert!(!out.iter().any(|m| matches!(m, ServerMessage::Movement { .. })), "{out:?}");
        assert!(out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 129, .. })), "{out:?}");
    }
}

/// A monster's fighter line, without `GM|`: cell, 1, 0, id, monster, -2, figure^size,
/// grade, colours, `0,0,0,0`, life, PA, PM, team (the layout is ours, not checked against the client).
fn monster_line(f: &Fighter, look: &Look) -> String {
    [
        format!("+{}", f.cell),
        "1".to_owned(),
        "0".to_owned(),
        f.id.to_string(),
        look.monster.to_string(),
        "-2".to_owned(),
        format!("{}^{}", look.figure, look.size),
        look.grade.to_string(),
        look.colors.join(";"),
        "0,0,0,0".to_owned(),
        f.max_life.to_string(),
        f.max_ap.to_string(),
        f.max_mp.to_string(),
        f.team.to_string(),
    ]
    .join(";")
}
