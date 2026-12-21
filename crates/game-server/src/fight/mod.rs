//! Fight against a monster group (S8; spec 41 §4j and §4k). The character walks next to a group and the fight starts:
//! the group leaves the map, the character is told the fight (`GJK`), the placement cells (`GP`) and the fighters'
//! cells (`GIC`). Each `Gp<cell>` moves the character inside its team's cells; `GR1` marks it ready, and when it is
//! ready the fight starts: `GIC`, `GS`, the turn order (`GTL`), the fighters' states (`GTM`) and the first turn (`GTS`).
//! Then, turn by turn: the character walks (`GA001`, `GA;129` for the MP spent), casts (`GA300`), passes (`Gt`); a
//! monster walks next to the character and hits it (`GA;100`), then its turn ends (`GTF`). A team with no fighter alive
//! ends the fight (`GE`); the character goes back to its map.
//!
//! Values that are ours, not the game's (a map without placement cells (`posicoes-luta.txt`) and the monster table's missing life,
//! AP or MP): the placement cells are the nearest candidates to the character (team 0) and to the group (team 1), the
//! character has 50 life, 6 AP and 3 MP, a monster has 20 life plus 10 per level of its grade, 6 AP and 3 MP, and the
//! turn lasts 30 seconds, the placement 45 seconds. Our fight rules (spec 41 §4k): adjacency is the diagonal neighbour
//! (the game fight grid has only the diagonal steps); a spell without a spell folder costs 3 AP, hits for 10 life at a distance of 1 to 6
//! cells; with `--spells` it takes the cost, range and damage of its level (spec 41 §4l); a monster hits for 5 life, costs no AP and moves with its MP; a fighter at 0 life
//! is dead (`GTM;1`, the game action 103 was not found, so it is not sent).

mod ai;
mod buffs;
mod challenges;
mod class_mods;
mod clock;
mod collector;
pub use collector::CollectorFoe;
mod prism;
pub use prism::{prism_sheet, PrismFoe, KIND_PRISM};
mod effects;
mod life;
mod messages;
mod movement;
mod options;
pub use options::{Departure, FightOption, FightOptions, TeamOptions};
mod pvp;
pub use pvp::{HonorEnd, PvpEnding};
mod states;
mod strike;
pub use strike::Weapon;
#[cfg(test)]
mod class_spells;
mod summons;
#[cfg(test)]
mod test_support;
mod traps;

pub use self::challenges::{Challenge, Challenges, Event as ChallengeEvent, Row as ChallengeRow, Verdict};
use self::{ai::*, buffs::*, effects::*, messages::*, movement::*, states::*, traps::*};
use crate::formulas::{self, Element, FightStats, Target};
use crate::monsters::{DropRule, Look, Sheet};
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

/// Cells the group of monsters may be placed on when the map has no cells of its own: eight, the most the reference
/// puts in a group (its largest `mobGroupsMaxSize` and the fixed group of 7552, spec 41 section 26).
const PLACES_PER_GROUP: usize = 8;

/// Placement time shown to the client, in milliseconds (our value).
pub const PLACEMENT_MS: i64 = 45_000;

/// Second placement time of a fight against a collector, in milliseconds: when its defenders were called, the fight waits
/// this long (or for every fighter to be ready again) before it starts (the reference schedules 15 seconds).
pub const DEFENDERS_WINDOW_MS: u64 = 15_000;

/// Turn time shown to the client, in milliseconds (our value).
pub const TURN_MS: i64 = 30_000;

/// Fight kind of a fight against monsters on the game.
pub const KIND_MONSTERS: i32 = 4;

/// Fight kind of a fight against a collector (spec 53 §5).
pub const KIND_COLLECTOR: i32 = 5;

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
    /// What the worn class pieces change in the character's spells (see [`ClassMod`]); empty without them.
    pub class_mods: Vec<ClassMod>,
    /// The weapon the character wears (spec 50 T228); None: it strikes with its fist.
    pub weapon: Option<Weapon>,
    /// The character's fighter line without its cell, id and team, which the fight
    /// gives when the character joins (spec 43, R8-O1).
    pub line: HeroLine,
}

/// One change a worn class piece makes to one spell of its wearer (the object effects 281 to 291): the effect gives the
/// kind of change and `value` its size. A spell takes only the first change it is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassMod {
    pub spell: u32,
    pub effect: u32,
    pub value: i64,
}

/// AP cost of a spell (our value).
pub const SPELL_AP: i64 = 3;

/// Life taken by a spell (our value, fixed).
pub const SPELL_DAMAGE: i64 = 10;

/// Farthest cell distance a spell reaches (our value).
pub const SPELL_RANGE: i32 = 6;

/// The AI number of the IA 102 monster, the monster that buffs and heals its allies (spec 44 §18).
pub const IA_102: u8 = 102;

/// The IA number of the IA 100 monster (spec 44 §77); its count per turn is [`IA_100_COUNT`].
pub const IA_100: u8 = 100;

/// The count of the IA 100 monster's turn: the game builds it with 4.
const IA_100_COUNT: u8 = 4;

/// The salt of the IA 100 monster's draws (the friend or the foe as target, the pick among the foes), apart from the others.
const IA_100_SALT: u64 = 0xC4AF_E000_0000_0001;

/// The steps of a IA 102 monster turn: 4, the count the game gives it (AI 102).
const IA_102_STEPS: u8 = 4;

/// The steps of a clone's turn: 4, the count the game gives the `Blocker` (spec 44 §81).
const BLOCKER_STEPS: u8 = 4;

/// The most loop iterations one turn of IA 1 takes. A loop guard of ours, not a rule of the game (spec 44 §29, choice c).
/// The game ends a turn by its count and the AP, but a repetition of a cast does not spend a count there: a spell
/// that costs no AP and has no other limit repeats without end in the game, and only this guard stops it. Until
/// that is read (spec 44, pending), this cap is the only stop for such a spell.
const IA1_STEP_CAP: u32 = 64;

/// The effect of the invisibility buff: a fighter that carries its buff is hidden (spec 44 R10, 3).
const INVISIBILITY_EFFECT: u32 = 150;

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
    /// The level of the fighter: a character's, a monster grade's or a summon's grade. A push blocked before all its
    /// cells reads the caster's level, the summoner's for a summon.
    pub level: u32,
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
    /// Kamas this fighter holds in the fight (effect 130). Starts at 0.
    pub kamas: i64,
    /// AP this fighter had when its turn opened, so effect 131 can read what the turn spent.
    pub ap_opened: i64,
    /// AP the turn has spent on spells and weapon strikes (what effect 131 counts: a gain or a loss of AP by an effect
    /// does not change it). Zero when the turn opens.
    pub ap_used: i64,
}

/// A cast that still counts for the limits of a spell: the spell, the fighter on the target cell (None for an empty
/// cell) and the turns left before the spell can be cast again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Launch {
    pub spell: u32,
    pub target: Option<i64>,
    pub cooldown: i32,
}

/// The state a monster's AI keeps between its turns: the game's `flag` and `stop` (IA 102 monster, spec 44 §18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IaState {
    pub flag: i8,
    pub stop: bool,
}

/// What the IA 100 monster keeps through its turn: the game's `flag`, `target` and `stop` (spec 44 §77). The game builds
/// a new IA 100 monster each turn, so this state starts over each turn.
#[derive(Debug, Clone, Copy)]
struct Ia100State {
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
    /// The level of the spell that put this buff, for one that acts again at the start of the holder's turn
    /// (spec 43 R18). 0 when nothing stored it; the return of spell then counts the level as 1.
    pub spell_level: u8,
    /// Whether an unbewitch (132) takes it off: false for the 101 and 127 losses put by
    /// a spell that is not in [`DEBUFF_SPELLS`], and for the effect 293.
    pub debuffable: bool,
    /// The effect a damage, life steal or heal over time (91 to 100, 108) applies again at the start of the holder's
    /// turn, with its dice (ours for the list); None for the other buffs.
    pub over_time: Option<Effect>,
    /// The line of a buff that reacts when its holder takes damage: the effects 9 (a step back that can cancel the
    /// hit), 79 (damage multiplied or turned into a heal), 107 (damage sent back), 131 (damage from AP spent, read at
    /// the end of the turn), 788 (a characteristic gained, up to a cap) and 606 to 609 and 611 (the dice of the
    /// characteristic the buff holds). None for the other buffs.
    pub on_hit: Option<Effect>,
    /// The state a 950 buff puts on its holder, taken off when the buff ends (spec 47 §5); None for the other buffs.
    pub state: Option<i64>,
}

/// The effects that act at the start of the holder's turn when they are buffs (the game's list, read
/// not yet confirmed against the game: to be checked. In this order.
const OVER_TIME_EFFECTS: [u32; 11] = [91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 108];

/// The order in which the buffs that act at the start of the holder's turn go (spec 43 R18): the 89 sits between 99 and 100.
const BEGIN_TURN_ORDER: [u32; 12] = [91, 92, 93, 94, 95, 96, 97, 98, 99, 89, 100, 108];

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
        || matches!(effect, 115 | 116 | 117 | 122 | 145)
        || STAT_BUFFS.contains(&(effect as i32))
        || CHARACTERISTIC_STEALS.iter().any(|(steal, _, _)| *steal == effect)
}

/// A character of either team: no monster sheet, not a summon and not a clone. A summon and a clone stay monsters for
/// erosion, the resistance cap and a buff of 0 turns. A monster on team 1 stays a monster.
fn is_player(f: &Fighter) -> bool {
    f.template.is_none() && f.summoner.is_none() && !f.clone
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
    /// The class changes of each character's spells, by id (worn class pieces; absent for a character without them).
    pub class_mods: BTreeMap<i64, Vec<ClassMod>>,
    /// The weapon each character strikes with, by id (absent for a character with no weapon).
    pub weapons: BTreeMap<i64, Weapon>,
    /// The fighters a weapon strike reaches, set for the length of the strike (the weapon type draws its own zone).
    strike_targets: Option<Vec<i64>>,
    /// The factor a weapon strike puts on the roll of its damage lines, in ten thousandths (the game's factor of the
    /// weapon mastery and of the class with that weapon); 10 000 outside a strike.
    strike_scale: i64,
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
    /// The traps and the glyphs on the map (spec 43 R14), and the levels of the spells they cast, kept by the casts.
    pub(super) traps: Vec<Trap>,
    pub(super) glyphs: Vec<Glyph>,
    zone_levels: BTreeMap<(u32, u8), SpellLevel>,
    /// The maximum life each character lost to erosion in this fight (spec 43 R17), kept to find its base maximum life.
    eroded: BTreeMap<i64, i64>,
    /// The level of the spell being cast, read by the return of spell (106, spec 43 R18); 0 when the caster did not set it.
    pub cast_level: u8,
    /// Level and reward of each monster of the group that fights (the ones that got a cell).
    foes: Vec<(u32, crate::monsters::Reward)>,
    /// The drops of each monster of `foes` (the rules of its grade) and the seed of the rolls of the fight.
    drops: Vec<Vec<DropRule>>,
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
    /// The fight was started by an NPC script, not by meeting a group on the map: it has no group to put back, but a
    /// won fight still counts for the quest objectives that ask to defeat a monster.
    pub scripted: bool,
    /// Characters whose player is away (disconnected) in this fight, with their count and name (spec 41 §7). Such a
    /// character keeps its place and its turns; empty while every character is connected.
    pub away: BTreeMap<i64, Away>,
    /// The away fighter whose turn the clock is counting, and the millisecond it began (spec 41 §7); None otherwise.
    away_since: Option<(i64, u64)>,
    /// Disconnections of each character in this fight: a reconnection does not take them off (spec 41 §12).
    disconnections: BTreeMap<i64, i32>,
    /// Characters that left the fight dead, at zero in their count or by the sixth disconnection (spec 41 §11, §12).
    left: BTreeSet<i64>,
    /// Cell of each fighter when the fight started (effect 784). Filled once, in `start_messages`.
    start_cells: BTreeMap<i64, i32>,
    /// Fighters whose life reached 0, in that order (effect 780). Setting life from a test does not record one.
    dead: Vec<i64>,
    /// The collector this fight is against (spec 53 §5), None for a fight against monsters.
    pub collector: Option<CollectorFoe>,
    /// The prism this fight is against (spec 41 §35c), None for any other fight.
    pub prism: Option<PrismFoe>,
    /// True once the defenders of the collector were called into team 1 (they come once, when the fight starts).
    pub defenders_called: bool,
    /// When the defenders of the collector were called (server clock): the second placement window that begins then
    /// lasts [`DEFENDERS_WINDOW_MS`], or until every fighter is ready again. None before they are called.
    pub defenders_window_since: Option<u64>,
    /// Characters watching the fight from the map (`GA903<fight>`), in the order they came (spec 41 §38).
    pub spectators: Vec<i64>,
    /// The spells each character of the fight knows, by id; the rules of challenges 7, 12, 14 and 15 read them.
    pub known_spells: BTreeMap<i64, Vec<u32>>,
    /// The flag the map shows while the fight is in its placement (`Gc+`), until the map is told it left.
    pub flag: Option<FightFlag>,
    /// The kind of a fight between two characters (spec 41 §29), None for a fight against monsters or a collector.
    pub pvp: Option<crate::pvp::PvpKind>,
    /// What the chiefs of the teams set: block joiners, party only, help, spectators (spec 41 §30).
    pub options: FightOptions,
    /// The challenges of the fight (spec 41 §31): off until [`Fight::with_challenges`].
    pub challenges: Challenges,
    /// Millisecond the placement began, when the fight was created (spec 41 §19); None until the caller sets it.
    placement_since: Option<u64>,
    /// The fighter whose turn the clock counts, and the millisecond its turn began (spec 41 §18); None between turns.
    turn_since: Option<(i64, u64)>,
    /// The initiative of each monster of the sheets (the characters carry theirs in the stat 174), for the turn order.
    monster_initiative: BTreeMap<i64, i64>,
    /// When set, the turn order is drawn again at the start of the fight, by initiative, alternating the teams.
    by_initiative: bool,
    /// The first turn after the start is a monster's: it still has to be played (see [`Fight::play_opening`]).
    opening_pending: bool,
    /// The millisecond the fight really started (`fL` shows it, not the placement); noted by [`Fight::mark_clock`].
    started_at: Option<u64>,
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
    /// The experience the character gave to its guild (spec 53 §2); it is not part of `xp`.
    pub guild_xp: u64,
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

/// The hunter job: its drops (action 1) come only for a character that knows it at the level they ask for.
pub const HUNTER_JOB: u32 = 41;

/// Salt of the draws of the collector's share of a fight (spec 53), apart from the others.
const COLLECTOR_SALT: u64 = 0xC011_EC70_0000_0006;

/// The salt of the tackle draws of a walk (spec 47 §16), apart from the others.
const TACKLE_SALT: u64 = 0x7AC1_E000_0000_0004;
/// Salt of the draws of the cell a hidden foe is guessed on (spec 44 §89).
const HIDDEN_SALT: u64 = 0x41DD_E000_0000_0005;

/// Whether a draw from 1 to `rate` gives `rate`: a chance of 1 in `rate`; never when `rate` is 0 (no draw).
fn one_in(seed: u64, rate: i64) -> bool {
    rate > 0 && (roll(seed, 0) % rate as u64) + 1 == rate as u64
}

/// The object of action 6 that only counts in one place, and the map of that place (a drop of the reference).
const CONDITION_BOUND_OBJECT: u32 = 2039;
const CONDITION_BOUND_MAP: u32 = 7388;

/// What the conditions of the drops ask about the winner and the place (spec 41 §4r): whether the winner has an object
/// (None for a winner that is not a character, a collector, for which those conditions never hold) and the side that
/// holds the subarea of the map (None when the map has no subarea).
#[derive(Default)]
pub struct DropEnv<'a> {
    pub owns: Option<&'a dyn Fn(u32) -> bool>,
    pub side: Option<u8>,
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

/// The spell 67: it needs a line of sight from the caster's neighbour cell in the direction of the target.
const SPELL_OF_THE_NEIGHBOUR_SIGHT: u32 = spells::SPELL_OF_THE_NEIGHBOUR_SIGHT;

/// The effect of a spell that is cast in a straight line (spec 44 §60): a spell with exactly one of them is a line spell.
const LINE_EFFECT: u32 = 6;

/// Most fighters of a team, and most characters of a group that shares a fight (the game caps the share at 8).
pub const TEAM_MAX: usize = 8;

/// The flag a fight in its placement shows on its map (`Gc+`): the kind and the two sides, and whether the map was
/// told the flag left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FightFlag {
    pub kind: u8,
    pub chief: retro_protocol::map::FlagSide,
    pub other: retro_protocol::map::FlagSide,
    pub gone: bool,
}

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

/// Turn order of a fight by the rule of the game: each team lists its fighters by initiative, highest first (on a tie
/// the one later in the list of the team goes first: the game picks the highest with "at least", so the last equal
/// one wins, and the iteration order of its table is not kept here, only the list order of the fight); the team with the highest initiative plays first (team 1 on a tie of the two bests), then the
/// teams alternate, and what is left of the longer team follows. `team0` and `team1` are (fighter id, initiative).
pub fn alternating_order(team0: &[(i64, i64)], team1: &[(i64, i64)]) -> Vec<i64> {
    let sorted = |team: &[(i64, i64)]| {
        let mut v = team.to_vec();
        // reversed first, so that the stable sort leaves the later of two equals ahead
        v.reverse();
        v.sort_by_key(|&(_, initiative)| std::cmp::Reverse(initiative));
        v
    };
    let (a, b) = (sorted(team0), sorted(team1));
    let best = |v: &[(i64, i64)]| v.first().map_or(0, |&(_, i)| i);
    let (first, second) = if best(&a) > best(&b) { (a, b) } else { (b, a) };
    let mut order = Vec::with_capacity(first.len() + second.len());
    let (mut x, mut y) = (first.into_iter(), second.into_iter());
    loop {
        match (x.next(), y.next()) {
            (None, None) => break,
            (p, q) => order.extend(p.into_iter().chain(q).map(|(id, _)| id)),
        }
    }
    order
}

/// The bonus of the number of characters that carry a fight (spec 42 §XP): the characters whose level is above a third
/// of the highest level count (at most 8), and the count maps to 0.5, 0.5, 2.1, 3.2, 4.3, 5.4, 6.5, 7.8 or 9.
fn party_bonus(winners: &[u32]) -> f64 {
    let top = winners.iter().copied().max().unwrap_or(0);
    let count = winners.iter().filter(|&&l| l > top / 3).count().min(8);
    [0.5, 0.5, 2.1, 3.2, 4.3, 5.4, 6.5, 7.8, 9.0][count]
}

/// The factor of the gap between the two sides of a fight: the ratio of the larger sum of levels to the smaller one
/// (losers against winners); 1 when it is under 3, its inverse otherwise. 0 when a side has no level.
pub fn group_factor(losers_levels: u32, winners_levels: u32) -> f64 {
    let (low, high) = (losers_levels.min(winners_levels), losers_levels.max(winners_levels));
    if low == 0 {
        return 0.0;
    }
    let ratio = f64::from(high) / f64::from(low);
    if ratio < 3.0 {
        1.0
    } else {
        1.0 / ratio
    }
}

/// Experience of each winner of a group fight, in the order of `winners` (their levels). A reading of
/// of the game (read only, our own words): each winner gets
/// `(1 + wisdom/100) * (bonus + rapport) * group_factor * group_xp / n`, where wisdom = level / 2 (no wisdom stat yet),
/// the bonus is [`party_bonus`], and `n` is the number of winners (at most `TEAM_MAX`). The rapport is 0.6 for
/// a single winner; otherwise the ratio of the levels of the losers to the levels of the winners: 1 when it is within
/// 0.9 to 1.1, its inverse when it is above 1, at least 0.01. No losers' levels (or no winner level) gives nothing.
/// `group_factor` is the same factor of `Fight::gain` (the monsters' level spread).
pub fn share_xp(group_xp: u64, group_factor: f64, winners: &[u32], losers_levels: u32) -> Vec<u64> {
    share_xp_with(group_xp, group_factor, winners, losers_levels, None)
}

/// [`share_xp`] with the wisdom given (the same for every winner) instead of half the level: the collector of a guild
/// has its own (spec 53 §3.4).
pub fn share_xp_with(
    group_xp: u64,
    group_factor: f64,
    winners: &[u32],
    losers_levels: u32,
    wisdom: Option<f64>,
) -> Vec<u64> {
    share_xp_bonus(group_xp, group_factor, winners, losers_levels, wisdom, 0)
}

/// [`share_xp_with`] with the experience percent of the challenges won (spec 41 §31) put on top: the factor
/// `1 + percent / 100` multiplies the share.
pub fn share_xp_bonus(
    group_xp: u64,
    group_factor: f64,
    winners: &[u32],
    losers_levels: u32,
    wisdom: Option<f64>,
    challenge_percent: u32,
) -> Vec<u64> {
    let each: Vec<(u32, f64)> =
        winners.iter().map(|&level| (level, wisdom.unwrap_or_else(|| f64::from(level) * 0.5))).collect();
    share_xp_wise(group_xp, group_factor, &each, losers_levels, challenge_percent)
}

/// The shares of [`share_xp_bonus`] with the wisdom of each winner given with its level: the game adds half the level to
/// the wisdom the character has (its total characteristic, the objects counted). The game divides the percent of the won
/// challenges by 100 in whole numbers (`1 + challenge / 100`), so a bonus under 100 gives nothing and 100 to 199 doubles.
pub fn share_xp_wise(
    group_xp: u64,
    group_factor: f64,
    winners: &[(u32, f64)],
    losers_levels: u32,
    challenge_percent: u32,
) -> Vec<u64> {
    if winners.is_empty() {
        return Vec::new();
    }
    let levels: Vec<u32> = winners.iter().map(|w| w.0).collect();
    let winners_levels: u32 = levels.iter().sum();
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
        .map(|&(_, wisdom)| {
            ((1.0 + wisdom / 100.0)
                * f64::from(1 + challenge_percent / 100)
                * (party_bonus(&levels) + rapport)
                * group_factor
                * group_xp as f64
                / size)
                .floor() as u64
        })
        .collect()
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
        Fight::new_on(grid, me, cell, group_cell, hero, members, candidates, None)
    }

    /// Like [`Fight::new`], with the placement cells of the map when it has them (the reference's `positions`): team 0
    /// is placed on the cells of the first list, starting on the one nearest to `cell`, and the group on the cells of
    /// the second. Without them the cells come from `candidates`, nearest first (our rule).
    #[allow(clippy::too_many_arguments)]
    pub fn new_on(
        grid: &Grid,
        me: i64,
        cell: i32,
        group_cell: i32,
        hero: Hero,
        members: &[(u32, u8, Sheet)],
        candidates: &[i32],
        map_places: Option<&[Vec<i32>; 2]>,
    ) -> Option<Fight> {
        if members.is_empty() {
            return None;
        }
        let (cell, team0, team1) = match map_places {
            Some([mine, theirs]) if !mine.is_empty() && !theirs.is_empty() => {
                let start = nearest(grid, cell, mine, 1)[0];
                let mut team0 = vec![start];
                team0.extend(mine.iter().copied().filter(|&c| c != start));
                (start, team0, theirs.clone())
            }
            _ => {
                let mut team0 = vec![cell];
                let others: Vec<i32> = candidates.iter().copied().filter(|&c| c != cell).collect();
                team0.extend(nearest(grid, cell, &others, PLACES_PER_TEAM - 1));
                let left: Vec<i32> = candidates.iter().copied().filter(|c| !team0.contains(c)).collect();
                (cell, team0, nearest(grid, group_cell, &left, PLACES_PER_GROUP))
            }
        };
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
            kamas: 0,
            ap_opened: hero.ap,
            level: hero.line.level.max(0) as u32,
            ap_used: 0,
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
                kamas: 0,
                ap_opened: sheet.ap,
                level: sheet.level,
                ap_used: 0,
            });
        }
        // The character plays first; the monsters follow by initiative, highest first (the order of the group on a tie).
        let mut monsters: Vec<&Fighter> = fighters[1..].iter().collect();
        let initiative = |f: &Fighter| members[(-(f.id - FIRST_MONSTER_ID)) as usize].2.initiative;
        monsters.sort_by_key(|f| std::cmp::Reverse(initiative(f)));
        // Heroes have no initiative yet: they play first, as the one character did (`i64::MAX`).
        let monster_turns: Vec<(i64, i64)> = monsters.iter().map(|f| (f.id, initiative(f))).collect();
        let order = turn_order(&[(me, i64::MAX)], &monster_turns);
        let monsters_initiative: BTreeMap<i64, i64> = monster_turns.iter().copied().collect();
        let foes = members.iter().take(team1.len()).map(|(_, _, sheet)| (sheet.level, sheet.reward)).collect();
        let drops = members.iter().take(team1.len()).map(|(_, _, sheet)| sheet.drops.clone()).collect();
        let seed = roll(me as u64, u64::from(group_cell as u32));
        Some(Fight {
            heroes: vec![me],
            fighters,
            summon_sheets: BTreeMap::new(),
            hero_lines: BTreeMap::from([(me, hero.line.clone())]),
            class_mods: BTreeMap::from([(me, hero.class_mods.clone())]),
            weapons: hero.weapon.iter().map(|w| (me, w.clone())).collect(),
            strike_scale: 10_000,
            strike_targets: None,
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
            traps: Vec::new(),
            glyphs: Vec::new(),
            zone_levels: BTreeMap::new(),
            eroded: BTreeMap::new(),
            cast_level: 0,
            foes,
            drops,
            seed,
            prospects: vec![(me, hero.prospecting)],
            ready: Vec::new(),
            map: 0,
            group: None,
            scripted: false,
            away: BTreeMap::new(),
            away_since: None,
            disconnections: BTreeMap::new(),
            left: BTreeSet::new(),
            start_cells: BTreeMap::new(),
            dead: Vec::new(),
            collector: None,
            prism: None,
            defenders_called: false,
            defenders_window_since: None,
            spectators: Vec::new(),
            known_spells: BTreeMap::new(),
            flag: None,
            pvp: None,
            options: FightOptions::default(),
            challenges: Challenges::on_map(grid.width, grid.height),
            placement_since: None,
            turn_since: None,
            monster_initiative: monsters_initiative,
            by_initiative: false,
            opening_pending: false,
            started_at: None,
        })
    }

    /// Adds the character `hero` to team 0 during the placement, on the first free cell of its team. It plays after the
    /// characters already in the fight (they have the same initiative). None when the fight started, the character is
    /// already in it, or no cell of the team is free.
    pub fn join_hero(&mut self, hero: i64, stats: Hero) -> Option<i32> {
        self.join_hero_in(0, hero, stats)
    }

    /// As [`Fight::join_hero`], into `team` (a fight between characters takes joiners on both sides).
    pub fn join_hero_in(&mut self, team: u8, hero: i64, stats: Hero) -> Option<i32> {
        if self.started || self.heroes.contains(&hero) || team > 1 {
            return None;
        }
        let cell =
            self.places[usize::from(team)].iter().copied().find(|&c| !self.fighters.iter().any(|f| f.cell == c))?;
        // among the characters the one with more initiative (the stat 174) plays first; a tie plays after those already there
        let mine = stats.stats.effect(crate::items::effect::INITIATIVE);
        let at = self
            .order
            .iter()
            .take_while(|id| {
                self.heroes.contains(id) && self.total_stats(**id).effect(crate::items::effect::INITIATIVE) >= mine
            })
            .count();
        self.order.insert(at, hero);
        self.heroes.push(hero);
        self.fighters.push(Fighter {
            id: hero,
            team,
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
            kamas: 0,
            ap_opened: stats.ap,
            level: stats.line.level.max(0) as u32,
            ap_used: 0,
        });
        self.prospects.push((hero, stats.prospecting));
        self.hero_lines.insert(hero, stats.line.clone());
        self.class_mods.insert(hero, stats.class_mods.clone());
        if let Some(weapon) = &stats.weapon {
            self.weapons.insert(hero, weapon.clone());
        }
        Some(cell)
    }

    /// True while the fighter `id` has life.
    pub fn is_alive(&self, id: i64) -> bool {
        self.alive(id)
    }

    /// `GJK`: the character joined the fight, in the placement phase.
    pub fn join(&self) -> ServerMessage {
        // a duel has the cancel button and no placement time; an attack has the time and no button (spec 41 §29)
        let (cancel_button, duel, time_ms) = match self.pvp {
            Some(crate::pvp::PvpKind::Challenge) => (true, true, 0),
            Some(crate::pvp::PvpKind::Aggression) => (false, true, PLACEMENT_MS),
            None => (true, false, PLACEMENT_MS),
        };
        ServerMessage::FightJoined(FightJoin {
            state: 2,
            cancel_button,
            duel,
            spectator: false,
            time_ms,
            kind: self.kind(),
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

    /// `Gp<cell>`: the character moves to a free cell of its team during the placement. Anything else is ignored (None).
    pub fn place(&mut self, hero: i64, cell: i32) -> Option<ServerMessage> {
        if self.started || !self.heroes.contains(&hero) || !self.places[usize::from(self.team_of(hero))].contains(&cell)
        {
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
        // a fight against a collector starts only once its defenders were called: the ready that calls them opens
        // their window, and the fight starts at its end or when every fighter is ready again (the reference)
        if self.collector.is_some() && self.defenders_window_since.is_none() {
            return messages;
        }
        messages.extend(self.start_messages());
        messages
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

    /// True while the fighter `id` has life.
    fn alive(&self, id: i64) -> bool {
        self.fighters.iter().any(|f| f.id == id && f.life > 0)
    }

    /// Records `id` in the death order when its life is already at 0. A second call does nothing.
    pub(super) fn note_death(&mut self, id: i64) {
        if self.dead.contains(&id) {
            return;
        }
        if self.fighters.iter().any(|f| f.id == id && f.life <= 0) {
            self.dead.push(id);
        }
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
    /// share (read only): for one character alone, experience = (1 + wisdom/100) * (0.5 + 0.6) * group factor * the sum
    /// of the experience of the group, where wisdom = level / 2 (no wisdom stat yet) and the group factor is [`group_factor`]
    /// of the sums of the levels of the group and of the character. Kamas: one roll per monster in its range.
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
        let levels: Vec<u32> = winners.iter().map(|(_, level)| *level).collect();
        let losers_levels: u32 = self.foes.iter().map(|(l, _)| *l).sum();
        let group_factor = group_factor(losers_levels, levels.iter().sum());
        // the wisdom of each winner is half its level plus the wisdom it fights with (base, objects and fight buffs)
        let each: Vec<(u32, f64)> = winners
            .iter()
            .map(|&(hero, level)| {
                let wisdom = if self.fighters.iter().any(|f| f.id == hero) {
                    self.total_stats(hero).effect(formulas::id::WISDOM)
                } else {
                    0
                };
                (level, f64::from(level) * 0.5 + wisdom as f64)
            })
            .collect();
        let xp = share_xp_wise(group, group_factor, &each, losers_levels, self.challenge_xp());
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
                Gain { xp, kamas, guild_xp: 0 }
            })
            .collect()
    }

    /// What a collector on the map takes of a won fight against monsters (spec 53 §3.4): its experience (a tenth of what
    /// a winner with its wisdom would get, `winners` being the levels of the characters), its kamas and its items.
    /// `wisdom` is the wisdom of the collector and `prospecting` the one of its guild.
    pub fn collector_share(&self, winners: &[u32], wisdom: f64, prospecting: u32) -> (u64, u64, Vec<(u32, u32)>) {
        if self.outcome() != Some(0) || self.foes.is_empty() {
            return (0, 0, Vec::new());
        }
        let group: u64 = self.foes.iter().map(|(_, reward)| reward.xp).sum();
        let losers_levels: u32 = self.foes.iter().map(|(l, _)| *l).sum();
        let group_factor = group_factor(losers_levels, winners.iter().sum());
        let xp = share_xp_with(group, group_factor, winners, losers_levels, Some(wisdom)).first().copied().unwrap_or(0);
        // the kamas: the game draws between the highest and the lowest total of the group, taking them in the order
        // (lowest, highest) of a function that expects (highest, lowest): it adds one to the lowest and the draw falls
        // from the highest down by a whole number below the difference
        let low: u64 = self.foes.iter().map(|(_, r)| u64::from(r.kamas_min)).sum();
        let high: u64 = self.foes.iter().map(|(_, r)| u64::from(r.kamas_max)).sum();
        let unit = (roll(self.seed, COLLECTOR_SALT) % 1_000_000) as f64 / 1_000_000.0;
        let kamas = ((unit * ((low as f64 + 1.0) - high as f64)) as i64 + high as i64).max(0) as u64;
        let total_prospecting: i64 = self.prospects.iter().map(|(_, p)| *p).sum::<i64>().max(0);
        let items = self.roll_items(
            roll(self.seed, COLLECTOR_SALT + 1),
            total_prospecting,
            u64::from(prospecting),
            |_| false,
            0,
            &DropEnv::default(),
            1,
        );
        (xp / 10, kamas, items)
    }

    /// The items the won fight gives, as (model, quantity) in model order. Our reading of the game drop
    /// and its roll, read only: each monster of the group rolls, for each of its drops, a chance of its grade times
    /// `max(prospection, 100) / 100`, and the drop comes when the roll is under it (roll in thousandths of a percent, from
    /// the seed of the fight). Only the drops with action -1 or -2 are rolled, and the ones of action 4 come by their quest condition (the others need a job or another condition); a
    /// drop whose ceil is over the prospection is not rolled; a drop with action -2 comes once per fight.
    pub fn items_won(&self) -> Vec<(u32, u32)> {
        self.heroes.first().map_or_else(Vec::new, |&hero| self.items_for(hero, |_| false))
    }

    /// The items the character `hero` gets from the won fight, with its own prospection (see `items_won`). The first
    /// character of the fight rolls with the seed of the fight; the others with a seed of their own.
    ///
    /// A drop of action 4 comes whenever `quest_holds` says its quest condition holds (no roll, no chance, as the
    /// reference does: its ceil still has to be within the prospection).
    pub fn items_for(&self, hero: i64, quest_holds: impl Fn(u32) -> bool) -> Vec<(u32, u32)> {
        self.items_for_hunter(hero, quest_holds, 0, &DropEnv::default())
    }

    /// [`Fight::items_for`] for a character whose hunter job (job 41) has level `hunter_level` (0 for a character that does
    /// not know the job). A drop of action 1 is rolled like the others, but only for a character that knows the job at a
    /// level at least the one the drop asks for (its `condition`, spec 41 §4r).
    ///
    /// `env` tells what the conditions of the other drops ask about the winner and the place (see [`DropEnv`]).
    pub fn items_for_hunter(
        &self,
        hero: i64,
        quest_holds: impl Fn(u32) -> bool,
        hunter_level: u32,
        env: &DropEnv,
    ) -> Vec<(u32, u32)> {
        self.items_for_hunter_rate(hero, quest_holds, hunter_level, env, 1)
    }

    /// [`Fight::items_for_hunter`] with the drop rate of the server: the reference multiplies the chance of every rolled
    /// drop by its configured rate (`system.server.game.rate.drop`, default 1). The drops of action 4 and the share of
    /// a collector do not take the rate, as in the reference.
    pub fn items_for_hunter_rate(
        &self,
        hero: i64,
        quest_holds: impl Fn(u32) -> bool,
        hunter_level: u32,
        env: &DropEnv,
        drop_rate: u32,
    ) -> Vec<(u32, u32)> {
        if self.outcome() != Some(0) {
            return Vec::new();
        }
        let prospecting = self.prospects.iter().find(|(id, _)| *id == hero).map_or(0, |(_, p)| *p);
        let seed = if self.heroes.first() == Some(&hero) { self.seed } else { roll(self.seed, hero as u64) };
        let factor = u64::try_from(prospecting.max(100)).unwrap_or(100) * u64::from(100 + self.challenge_drop()) / 100;
        // the ceil of a drop is compared with the prospecting of the whole winning side, as the game sums it (a group of
        // three characters of 100 reaches a ceil of 300), and the challenges raise that sum as they raise the chance
        let team = self.team_heroes(self.team_of_hero(hero));
        let side: i64 = self.prospects.iter().filter(|(id, _)| team.contains(id)).map(|(_, p)| *p).sum::<i64>().max(0);
        let ceiling = side * i64::from(100 + self.challenge_drop()) / 100;
        self.roll_items(seed, ceiling, factor, quest_holds, hunter_level, env, drop_rate)
    }

    /// The roll of the drops: a drop whose ceil is over `ceiling` is not rolled; the chance of a drop is its chance times
    /// `factor`, the drop rate, over 100.
    #[allow(clippy::too_many_arguments)]
    fn roll_items(
        &self,
        seed: u64,
        ceiling: i64,
        factor: u64,
        quest_holds: impl Fn(u32) -> bool,
        hunter_level: u32,
        env: &DropEnv,
        drop_rate: u32,
    ) -> Vec<(u32, u32)> {
        let mut won: BTreeMap<u32, u32> = BTreeMap::new();
        let mut once: Vec<u32> = Vec::new();
        let mut index = 0u64;
        for rules in &self.drops {
            for rule in rules {
                if !matches!(rule.action, -1 | -2 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9)
                    || i64::from(rule.ceil) > ceiling
                    || once.contains(&rule.model)
                {
                    continue;
                }
                // a drop of the hunter job: only for a hunter of the level it asks for
                if rule.action == 1 && (hunter_level == 0 || hunter_level < rule.condition) {
                    continue;
                }
                if rule.action == 4 {
                    if quest_holds(rule.condition) {
                        *won.entry(rule.model).or_default() += 1;
                    }
                    continue;
                }
                let jet = roll(seed, index) % 100_000;
                index += 1;
                let chance = u64::from(rule.chance).saturating_mul(factor).saturating_mul(u64::from(drop_rate)) / 100;
                if jet < chance {
                    let Some(quantity) = self.drop_quantity(rule, env, roll(seed, index + (1 << 32))) else {
                        continue;
                    };
                    *won.entry(rule.model).or_default() += quantity;
                    if rule.action == -2 {
                        once.push(rule.model);
                    }
                }
            }
        }
        won.into_iter().collect()
    }

    /// What a drop whose roll came gives: the quantity, or None when its condition does not hold for the winner or the
    /// place. Action 2 asks for the map to be in its list; action 3 for the side that holds the subarea (condition 1, 3
    /// as they are, 0 and 2 both for the second side, another value for any holder; a map without a subarea gives
    /// nothing); action 5 for the winner not to have the object; action 6 for it to have the object of the condition
    /// (the one object of [`CONDITION_BOUND_OBJECT`] only counts on [`CONDITION_BOUND_MAP`]); action 7 both the map and the
    /// missing object; action 8 a quantity between the two bounds of its list. The others give one.
    fn drop_quantity(&self, rule: &DropRule, env: &DropEnv, draw: u64) -> Option<u32> {
        let owns = |model: u32| env.owns.is_some_and(|f| f(model));
        let has_player = env.owns.is_some();
        let on_map = rule.list.contains(&self.map);
        let ok = match rule.action {
            2 => on_map,
            3 => match (env.side, rule.condition) {
                (None, _) => false,
                (Some(side), 0 | 2) => side == 2,
                (Some(side), 1) => side == 1,
                (Some(side), 3) => side == 3,
                (Some(_), _) => true,
            },
            5 => has_player && !owns(rule.model),
            6 => owns(rule.condition) && (rule.condition != CONDITION_BOUND_OBJECT || self.map == CONDITION_BOUND_MAP),
            7 => has_player && !owns(rule.model) && on_map,
            _ => true,
        };
        if !ok {
            return None;
        }
        if rule.action == 8 {
            let (&low, &high) = (rule.list.first()?, rule.list.get(1)?);
            return Some(low + u32::try_from(draw % (u64::from(high.saturating_sub(low)) + 1)).unwrap_or(0));
        }
        Some(1)
    }

    /// The end of the fight (`GE`, the game layout read in `retro_protocol::fight::read_fight_end`): the header
    /// `<time>|<character>|0|`, then one entry for the character, `2;<id>;<name>;<level>;<figure>;<dead 1/0>;<xp min>;
    /// <xp>;<xp max>;<xp won>;;;<items>;<kamas won>|` (the guild experience is empty when the character gave none, the mount's always; the items are `model~quantity`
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
                // with defenders on the collector's side the entry says which side the character was on (2 won, 0 lost)
                let situation = if self.collector.is_some() && !self.team_heroes(1).is_empty() && self.hero_lost(e.hero)
                {
                    0
                } else {
                    2
                };
                format!(
                    "{situation};{id};{name};{level};{figure};{dead};{min};{xp};{max};{won};{guild};;{items};{kamas}|",
                    id = e.hero,
                    name = who.name,
                    level = who.level,
                    figure = who.figure,
                    min = who.xp_min,
                    xp = who.xp,
                    max = who.xp_max,
                    won = e.gain.xp,
                    guild = if e.gain.guild_xp == 0 { String::new() } else { e.gain.guild_xp.to_string() },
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

    /// `Gt`: the character passes its turn. The others play in their order and the next turn of the character starts.
    pub fn pass(&mut self, hero: i64, grid: &Grid, table: &SpellTable) -> Vec<ServerMessage> {
        if !self.is_my_turn(hero) {
            return Vec::new();
        }
        let mut out = self.poison_from_ap(hero);
        out.extend(self.glyphs_at_turn_end(grid, hero));
        out.extend(self.end_turn_buffs_on(hero, Some(grid)));
        out.extend(self.challenges_turn_end(hero));
        out.push(ServerMessage::TurnFinished(hero));
        self.next_turn(grid, table, &mut out);
        out.extend(self.challenges_settle());
        out
    }

    /// The first living fighter on `cell` that is not carried (spec 43 R12), None for a cell with nobody on it.
    fn fighter_on_cell(&self, cell: i32) -> Option<i64> {
        self.fighters.iter().find(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none()).map(|f| f.id)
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
                f.ap_opened = f.ap;
                f.ap_used = 0;
            }
            self.begin_turn_effects(grid, id, out);
            if self.outcome().is_some() {
                return;
            }
            // a fighter killed by an over-time effect does not play its turn
            if !self.alive(id) {
                continue;
            }
            // effect 140, or the morph 149 of spell 197, ends the turn before it is announced
            if self.skips_opening(id) {
                self.close_skipped_turn(grid, id, out);
                continue;
            }
            out.extend(self.challenges_turn_start(id));
            out.push(self.states());
            out.push(ServerMessage::TurnStarted { id, time_ms: TURN_MS });
            out.extend(self.glyphs_at_turn_start(grid, id));
            if self.outcome().is_some() {
                return;
            }
            // a 140 that arrived with the opening glyphs still ends the turn, after the start packet
            if self.buff_active(id, 140) {
                self.close_skipped_turn(grid, id, out);
                continue;
            }
            if self.heroes.contains(&id) {
                return;
            }
            self.monster_turn(grid, table, id, out);
            if self.outcome().is_some() {
                return;
            }
            out.extend(self.poison_from_ap(id));
            out.extend(self.glyphs_at_turn_end(grid, id));
            out.extend(self.end_turn_buffs_on(id, Some(grid)));
            out.push(ServerMessage::TurnFinished(id));
        }
    }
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
    fn the_teams_alternate_from_the_one_with_the_best_initiative() {
        // team 0 has the fastest (90): it opens; each team lists by initiative; the longer team ends the order
        let order = alternating_order(&[(10, 50), (11, 90)], &[(-2000, 70), (-2001, 20), (-2002, 10)]);
        assert_eq!(order, vec![11, -2000, 10, -2001, -2002]);
        // a tie of the two bests opens with team 1
        assert_eq!(alternating_order(&[(10, 40)], &[(-2000, 40)]), vec![-2000, 10]);
    }

    #[test]
    fn the_start_draws_the_order_by_initiative_only_when_asked() {
        use crate::fight::test_support::*;
        let mut fight = Fight::new(&grid(), 1, 200, 150, hero(), &members(), &cells()).unwrap();
        let before = fight.order.clone();
        // the hero has initiative 0 and monster 9001 has 10: asked, the monster opens
        let mut drawn =
            Fight::new(&grid(), 1, 200, 150, hero(), &members(), &cells()).unwrap().with_initiative_order(true);
        drawn.start_on_time();
        assert!(drawn.order[0] < 0, "{:?}", drawn.order);
        fight.start_on_time();
        assert_eq!(fight.order, before);
    }

    #[test]
    fn a_monster_that_opens_the_fight_plays_its_turn_at_the_start() {
        use crate::fight::test_support::*;
        let g = grid();
        let table = SpellTable::default();
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap().with_initiative_order(true);
        fight.start_on_time();
        assert!(fight.order[0] < 0, "the monster opens");
        let out = fight.play_opening(&g, &table);
        assert!(out.iter().any(|m| matches!(m, ServerMessage::TurnFinished(id) if *id < 0)), "{out:?}");
        assert!(fight.heroes.contains(&fight.order[fight.current]), "and the turn comes to the character");
        assert!(fight.play_opening(&g, &table).is_empty(), "once");
    }

    #[test]
    fn inside_a_team_the_later_of_two_equal_initiatives_goes_first() {
        assert_eq!(alternating_order(&[(10, 40), (11, 40), (12, 90)], &[]), vec![12, 11, 10]);
    }

    #[test]
    fn between_two_characters_on_a_tie_the_list_order_holds() {
        assert_eq!(turn_order(&[(10, 40), (11, 40)], &[]), vec![10, 11]);
        assert_eq!(turn_order(&[], &[(-2000, 40), (-2001, 40)]), vec![-2000, -2001]);
    }

    #[test]
    fn a_single_winner_gets_the_share_of_one_alone() {
        // (1 + 5/100) * (0.5 + 0.6) * 1000 = 1155, floating point may leave it a unit short.
        let [xp] = share_xp(1000, 1.0, &[10], 0)[..] else { panic!("one winner, one share") };
        assert!((1154..=1155).contains(&xp), "got {xp}");
    }

    #[test]
    fn two_winners_of_the_same_level_split_the_group_equally() {
        // rapport 10/20 = 0.5, bonus of two characters 2.1: (1 + 5/100) * 2.6 * 1000 / 2 = 1365.
        let shares = share_xp(1000, 1.0, &[10, 10], 10);
        assert!((1364..=1365).contains(&shares[0]) && shares[0] == shares[1], "{shares:?}");
    }

    #[test]
    fn the_bonus_counts_the_characters_above_a_third_of_the_highest_level() {
        assert_eq!(party_bonus(&[30, 11, 10]), 2.1);
        assert_eq!(party_bonus(&[30, 11, 11, 11]), 4.3);
        assert_eq!(party_bonus(&[5]), 0.5);
        assert_eq!(group_factor(40, 40), 1.0);
        assert_eq!(group_factor(60, 20), 1.0 / 3.0);
        assert_eq!(group_factor(0, 20), 0.0);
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
    use super::*;
    use crate::fight::test_support::*;

    #[test]
    fn the_cells_of_the_map_place_both_teams_when_it_has_them() {
        let own = [vec![300, 301, 302], vec![100, 101, 102]];
        let fight = Fight::new_on(&grid(), 1, 302, 150, hero(), &members(), &cells(), Some(&own)).unwrap();
        // the character starts on the place nearest to the cell it walked to, and the team keeps all its places
        assert_eq!(fight.places[0], vec![302, 300, 301]);
        assert_eq!(fight.fighters[0].cell, 302);
        assert_eq!(fight.places[1], vec![100, 101, 102]);
        assert_eq!((fight.fighters[1].cell, fight.fighters[2].cell), (100, 101));
        // a map without cells (or with an empty team) places by distance, as `Fight::new` does
        let none = Fight::new_on(&grid(), 1, 200, 150, hero(), &members(), &cells(), None).unwrap();
        assert_eq!(none.places, Fight::new(&grid(), 1, 200, 150, hero(), &members(), &cells()).unwrap().places);
        let empty = [vec![300], Vec::new()];
        let same = Fight::new_on(&grid(), 1, 200, 150, hero(), &members(), &cells(), Some(&empty)).unwrap();
        assert_eq!(same.places, none.places);
    }

    #[test]
    fn a_group_of_eight_fights_whole_on_eight_places() {
        let sheet = members().remove(0);
        let eight: Vec<_> = (0..8).map(|_| sheet.clone()).collect();
        let fight = Fight::new(&grid(), 1, 200, 150, hero(), &eight, &cells()).unwrap();
        assert_eq!(fight.fighters.iter().filter(|f| f.team == 1).count(), 8);
        let nine: Vec<_> = (0..9).map(|_| sheet.clone()).collect();
        let fight = Fight::new(&grid(), 1, 200, 150, hero(), &nine, &cells()).unwrap();
        assert_eq!(fight.fighters.iter().filter(|f| f.team == 1).count(), PLACES_PER_GROUP);
    }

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
    fn a_foe_on_another_diagonal_is_checked_the_same_way() {
        // the foe on diagonal 5 (f) is a neighbour too: the sure tackle cuts the walk as well
        let (g, mut fight, path) = walk_next_to_foe(30, 5);
        let out = fight.walk(1, &g, &path);
        assert!(matches!(out[0], ServerMessage::GameAction { kind: 104, .. }), "{out:?}");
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
    fn a_won_fight_rolls_its_drops_from_its_seed_and_the_end_lists_them() {
        // Invented items (not the dump): 9101 always drops (100 %), 9102 never (0 %), 9103 has a ceil over the
        // prospection of 100, 9104 is a job drop (action 1, not rolled), 9105 is a drop of action -2 (once per fight).
        let rule =
            |model, action, ceil, chance| DropRule { model, action, ceil, chance, condition: 0, list: Vec::new() };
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
    fn a_drop_of_action_1_comes_only_to_a_hunter_of_the_level_it_asks_for() {
        use crate::monsters::DropRule;
        // Invented item 9108, a sure drop of the hunter job from level 20.
        let (_grid, mut fight) = started();
        fight.foes = vec![(3, crate::monsters::Reward::default())];
        fight.drops = vec![vec![DropRule {
            model: 9108,
            action: 1,
            ceil: 100,
            chance: 100_000,
            condition: 20,
            list: Vec::new(),
        }]];
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        assert!(fight.items_for(1, |_| false).is_empty(), "no hunter job");
        assert!(fight.items_for_hunter(1, |_| false, 0, &DropEnv::default()).is_empty(), "level 0 is no job");
        assert!(fight.items_for_hunter(1, |_| false, 19, &DropEnv::default()).is_empty(), "a level too low");
        assert_eq!(fight.items_for_hunter(1, |_| false, 20, &DropEnv::default()), vec![(9108, 1)]);
    }

    #[test]
    fn the_drops_with_a_condition_come_only_where_and_to_whom_the_condition_holds() {
        // Invented items. Every drop is a sure one (100 %); the condition decides.
        let (_grid, mut fight) = started();
        fight.foes = vec![(3, crate::monsters::Reward::default())];
        let map = fight.map;
        let rule = |model, action, condition, list: Vec<u32>| DropRule {
            model,
            action,
            ceil: 0,
            chance: 100_000,
            condition,
            list,
        };
        fight.drops = vec![vec![
            rule(9201, 2, 0, vec![map + 1, map]),
            rule(9202, 2, 0, vec![map + 1]),
            rule(9203, 3, 1, Vec::new()),
            rule(9204, 3, 3, Vec::new()),
            rule(9205, 3, 0, Vec::new()),
            rule(9206, 5, 0, Vec::new()),
            rule(9207, 5, 0, Vec::new()),
            rule(9208, 6, 9300, Vec::new()),
            rule(9209, 6, 9301, Vec::new()),
            rule(9210, 7, 0, vec![map]),
            rule(9211, 7, 0, vec![map + 1]),
            rule(9212, 8, 0, vec![3, 3]),
            rule(9213, 9, 0, Vec::new()),
        ]];
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        let owns = |model: u32| model == 9207 || model == 9300;
        let env = DropEnv { owns: Some(&owns), side: Some(2) };
        let got: Vec<u32> = fight.items_for_hunter(1, |_| false, 0, &env).iter().map(|(m, _)| *m).collect();
        // map list ok (9201), side 1 and 3 no, side 0 reads as 2 (9205), does not own 9206 (yes) and owns 9207 (no),
        // owns 9300 (9208) and not 9301, map ok and missing (9210), map elsewhere (no), quantity 3 (9212), plain (9213)
        assert_eq!(got, vec![9201, 9205, 9206, 9208, 9210, 9212, 9213]);
        assert_eq!(fight.items_for_hunter(1, |_| false, 0, &env).iter().find(|(m, _)| *m == 9212), Some(&(9212, 3)));
        // a map without a subarea and a winner that is not a character: none of the conditions on them hold
        let got: Vec<u32> =
            fight.items_for_hunter(1, |_| false, 0, &DropEnv::default()).iter().map(|(m, _)| *m).collect();
        assert_eq!(got, vec![9201, 9212, 9213]);
    }

    #[test]
    fn a_drop_of_action_4_comes_when_its_quest_condition_holds_whatever_the_chance() {
        use crate::monsters::DropRule;
        // Invented items: 9106 of quest 77 with a 0 % chance, 9107 of quest 78 with a ceil over the prospection.
        let (_grid, mut fight) = started();
        fight.foes = vec![(3, crate::monsters::Reward::default())];
        fight.drops = vec![vec![
            DropRule { model: 9106, action: 4, ceil: 0, chance: 0, condition: 77, list: Vec::new() },
            DropRule { model: 9107, action: 4, ceil: 150, chance: 100_000, condition: 78, list: Vec::new() },
        ]];
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        assert!(fight.items_for(1, |_| false).is_empty(), "no condition, no drop");
        assert_eq!(fight.items_for(1, |quest| quest == 77 || quest == 78), vec![(9106, 1)], "the ceil still holds");
    }

    #[test]
    fn the_server_drop_rate_multiplies_the_chance_of_the_rolled_drops_like_the_reference() {
        use crate::monsters::DropRule;
        // Invented item 9109 with a 40 % chance (40 000 in thousandths of a percent).
        let rule = DropRule { model: 9109, action: -1, ceil: 100, chance: 40_000, condition: 0, list: Vec::new() };
        let (_grid, mut fight) = started();
        fight.foes = vec![(3, crate::monsters::Reward::default())];
        fight.drops = vec![vec![rule]];
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        // the first roll of this fight is 51 665 thousandths of a percent: above 40 000, under 80 000
        assert_eq!(roll(fight.seed, 0) % 100_000, 51_665);
        assert!(fight.items_for_hunter(1, |_| false, 0, &DropEnv::default()).is_empty());
        let base = fight.items_for_hunter(1, |_| false, 0, &DropEnv::default());
        assert_eq!(fight.items_for_hunter_rate(1, |_| false, 0, &DropEnv::default(), 1), base, "rate 1 keeps the roll");
        assert_eq!(
            fight.items_for_hunter_rate(1, |_| false, 0, &DropEnv::default(), 2),
            vec![(9109, 1)],
            "rate 2 doubles the chance"
        );
        // a roll under the base chance comes at both rates
        fight.drops[0][0].chance = 60_000;
        assert_eq!(fight.items_for_hunter_rate(1, |_| false, 0, &DropEnv::default(), 1), vec![(9109, 1)]);
        assert_eq!(fight.items_for_hunter_rate(1, |_| false, 0, &DropEnv::default(), 2), vec![(9109, 1)]);
    }

    #[test]
    fn the_prospection_of_the_worn_objects_lets_a_higher_ceil_drop() {
        use crate::monsters::DropRule;
        // Invented item 9103 with a ceil of 150: out of reach of the base prospection (100), in reach with 160.
        let (_grid, mut fight) = started();
        fight.foes = vec![(3, crate::monsters::Reward::default())];
        fight.drops = vec![vec![DropRule {
            model: 9103,
            action: -1,
            ceil: 150,
            chance: 100_000,
            condition: 0,
            list: Vec::new(),
        }]];
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        assert!(fight.items_won().is_empty(), "the base prospection is under the ceil");
        fight.prospects = vec![(1, 160)];
        assert_eq!(fight.items_won(), vec![(9103, 1)], "the worn objects add to the prospection");
    }

    #[test]
    fn the_wisdom_of_the_character_raises_its_experience_as_the_reference_sums_it() {
        let reward = |xp| crate::monsters::Reward { xp, kamas_min: 0, kamas_max: 0 };
        let (_grid, mut fight) = started();
        fight.foes = vec![(1, reward(200))];
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        // level 1 and no wisdom: (1 + 0.5 / 100) * (0.5 + 0.6) * 200
        let plain = fight.gain(1, 1).xp;
        assert_eq!(plain, 221);
        fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().stats.add(formulas::id::WISDOM, 50);
        // (1 + (0.5 + 50) / 100) * 1.1 * 200 = 331.1
        assert_eq!(fight.gain(1, 1).xp, 331);
    }

    #[test]
    fn the_ceil_of_a_drop_counts_the_prospecting_of_the_whole_winning_side() {
        use crate::monsters::DropRule;
        let (_grid, mut fight) = started();
        fight.foes = vec![(3, crate::monsters::Reward::default())];
        fight.drops = vec![vec![DropRule {
            model: 9104,
            action: -1,
            ceil: 250,
            chance: 100_000,
            condition: 0,
            list: Vec::new(),
        }]];
        set_life(&mut fight, FIRST_MONSTER_ID, 0);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        fight.prospects = vec![(1, 100)];
        assert!(fight.items_for(1, |_| false).is_empty(), "100 is under a ceil of 250");
        // a second character of the same side adds its 150: the game sums the winners
        fight.heroes.push(2);
        fight.prospects.push((2, 150));
        assert_eq!(fight.items_for(1, |_| false), vec![(9104, 1)]);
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
    fn a_buff_of_no_duration_on_a_player_goes_at_the_end_of_its_turn_and_one_of_minus_one_stays() {
        let (_, mut fight) = started();
        fight.add_buff(1, MONSTER, 131, 1, 0, 585);
        fight.add_buff(1, MONSTER, 131, 1, -1, 585);
        let held = |fight: &Fight| fight.fighters.iter().find(|f| f.id == 1).map_or(0, |f| f.buffs.len());
        assert_eq!(held(&fight), 2);
        fight.end_turn_buffs(1);
        assert_eq!(held(&fight), 1, "the buff with no turns went, the endless one stayed");
        fight.end_turn_buffs(1);
        assert_eq!(held(&fight), 1);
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

    #[test]
    fn the_79_draw_is_under_the_chance_about_as_often_as_the_chance() {
        let (_g, mut fight) = started();
        monster_with_life(&mut fight, 20);
        fight.put_reacting(1, MONSTER, &line_79(1, 1, 30), 900);
        let heals = (0..2000u64).filter(|&seed| fight.on_hit_buffs(1, MONSTER, seed, 1, 900, 10).0 < 0).count();
        assert!((520..=680).contains(&heals), "about 30% of 2000 draws heal, got {heals}");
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
        // the team of the character follows the join (spec 41 §8 item 3), led by the first character
        assert!(matches!(packets[1], ServerMessage::FightTeamMember { leader: 1, id: 2, .. }), "{packets:?}");
        assert!(matches!(packets[2], ServerMessage::MapActors(_)), "{packets:?}");
        assert_eq!(packets[3], ServerMessage::FightStarted);
        assert_eq!(packets[4], ServerMessage::TurnOrder(order));
        assert_eq!(packets[5], ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS });
    }

    #[test]
    fn a_character_that_comes_back_gets_the_morph_and_invisibility_actions_before_their_buffs() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        fight.add_buff(2, 1, 149, 7, 3, 900);
        fight.add_buff(2, 1, 150, 0, 2, 901);
        fight.disconnect(2, "Beta", &g, &table);
        let packets = fight.rejoin(2, 0);
        let figure = fight.default_figure(2);
        let morph = packets
            .iter()
            .position(|m| matches!(m, ServerMessage::GameAction { kind: 149, .. }))
            .unwrap_or_else(|| panic!("{packets:?}"));
        let invisible = packets.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: 150, .. })).unwrap();
        let buffs: Vec<_> = (0..packets.len()).filter(|&i| matches!(packets[i], ServerMessage::FightBuff(_))).collect();
        assert!(morph < invisible && buffs.contains(&(morph + 1)) && buffs.contains(&(invisible + 1)), "{packets:?}");
        let turns = |kind: i32| match &packets[if kind == 149 { morph } else { invisible }] {
            ServerMessage::GameAction { action: None, kind: k, fields } if *k == kind => fields.clone(),
            other => panic!("{other:?}"),
        };
        let morph_turns =
            fight.fighters.iter().find(|f| f.id == 2).unwrap().buffs.iter().find(|b| b.effect == 149).unwrap().turns;
        assert_eq!(turns(149), vec!["1".to_owned(), format!("2,{figure},7,{morph_turns}")]);
        assert_eq!(turns(150)[0], "1");
    }

    #[test]
    fn a_character_that_comes_back_keeps_its_cell_life_and_buffs() {
        let (g, mut fight) = started_two();
        let table = SpellTable::default();
        fight.put_reacting(1, 2, &line_788(125, 20), 900);
        let before = fight.fighters.iter().find(|f| f.id == 2).map(|f| (f.cell, f.life, f.buffs.len())).unwrap();
        let buffs = fight.resent_buffs();
        assert!(!buffs.is_empty(), "the buff shows in the resent buffs");
        fight.disconnect(2, "Beta", &g, &table);
        fight.rejoin(2, 0);
        let after = fight.fighters.iter().find(|f| f.id == 2).map(|f| (f.cell, f.life, f.buffs.len())).unwrap();
        assert_eq!(before, after);
        assert_eq!(fight.resent_buffs(), buffs);
    }

    #[test]
    fn a_character_that_comes_back_into_a_placement_gets_the_join_the_fighters_and_the_places() {
        let g = grid();
        let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
        let packets = fight.rejoin(1, 0);
        assert!(matches!(packets[0], ServerMessage::FightJoined(FightJoin { state: 2, .. })), "{packets:?}");
        assert!(matches!(packets[1], ServerMessage::FightTeamMember { leader: 1, id: 1, .. }), "{packets:?}");
        assert!(matches!(packets[2], ServerMessage::MapActors(_)), "{packets:?}");
        assert!(matches!(packets[3], ServerMessage::FightPlaces(_)), "{packets:?}");
        // the carried and carrier states are taken off the character, for everyone (spec 41 §8 item 3)
        for (i, state) in [(4, 8), (5, 3)] {
            assert_eq!(
                packets[i],
                ServerMessage::GameAction { action: None, kind: 950, fields: vec!["1".into(), format!("1,{state},0")] }
            );
        }
        assert_eq!(packets.len(), 6);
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
    fn a_dead_ally_is_skipped_and_the_fighter_is_not_its_own_friend() {
        let (g, mut fight) = started();
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 0);
        assert_eq!(fight.nearest_friend_no_summon(&g, FIRST_MONSTER_ID), None);
        set_life(&mut fight, FIRST_MONSTER_ID - 1, 60);
        assert_eq!(fight.nearest_friend_no_summon(&g, FIRST_MONSTER_ID), Some(FIRST_MONSTER_ID - 1));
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
    fn next_to_is_true_only_on_the_four_diagonals() {
        let g = grid();
        let c = 200;
        for d in [1u8, 3, 5, 7] {
            assert!(is_next_to(&g, c, g.neighbor(c, d, false)), "direction {d}");
        }
        assert!(!is_next_to(&g, c, c + 1), "a straight neighbour is not next to");
        assert!(!is_next_to(&g, c, g.neighbor(c, 1, false) + 1));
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
}
