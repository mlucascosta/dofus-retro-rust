//! The challenges of a fight against monsters (spec 41 §31): one extra rule drawn at the start of the fight, kept
//! while it goes on and settled at its end. A challenge that holds gives its experience and drop percent to the whole
//! team (`Fight::gains`, `Fight::items_for`). The table of numbers is the game's (id, experience, drop, bonus per monster
//! and the condition bits); the rules are our reading of the reference, written from its behaviour.
//!
//! The tracker watches the fight through events (turn start and end, a walk, a cast, a hit, a heal, a drain, a death).
//! The cast and strike wrappers read the events from what a cast changed (life, AP, MP and buffs of each fighter), so the
//! effect code needs no hook of its own.

use super::*;

/// One row of the table of challenges (`desafios.txt`, from the game's data): id, experience percent, drop percent,
/// bonus per monster of the group and the condition bits (1 several foes, 2 several allies, 4 both sexes among the allies,
/// 8 an even number of foes, 16 not alone, as read by [`eligible`]; bit 16 also asks for more than one character). The
/// fight draws from the table it is given (`Fight::with_challenge_table`); the engine keeps no table of its own.
pub type Row = (u32, u32, u32, u32, u32);

/// Challenges that move the character: only one of them is drawn at a time. The same for the other four groups.
const MOVING: [u32; 7] = [1, 2, 8, 36, 37, 39, 40];
const TARGETING: [u32; 10] = [3, 4, 10, 25, 31, 32, 34, 35, 38, 42];
const SPELLS: [u32; 8] = [5, 6, 9, 11, 19, 20, 24, 41];
const KILLERS: [u32; 7] = [28, 29, 30, 44, 45, 46, 48];
const HEALS: [u32; 2] = [18, 43];

/// Challenges a boss template forbids: (template, challenges).
const BOSS_BANS: [(u32, &[u32]); 14] = [
    (1045, &[37, 8, 1, 2]),
    (1072, &[36, 20]),
    (1085, &[36, 20]),
    (1086, &[36, 20]),
    (1087, &[36, 20]),
    (1071, &[9, 22, 17, 47]),
    (780, &[35, 25, 4, 32, 3, 31, 34]),
    (113, &[12, 15, 7, 41]),
    (612, &[20, 37]),
    (478, &[20]),
    (568, &[20]),
    (940, &[20]),
    (1188, &[20, 46, 44]),
    (865, &[31, 32]),
];

/// Templates that cancel the "far foes" condition of challenge 36 (they come to the character).
const NEAR_TEMPLATES: [u32; 22] =
    [98, 111, 120, 382, 473, 794, 796, 800, 801, 803, 805, 806, 807, 808, 841, 847, 868, 970, 171, 200, 666, 582];

/// The spells the challenges 7, 12, 14 and 15 are about.
const SPELL_CHALLENGES: [u32; 4] = [367, 373, 101, 370];

/// The damage effects the rules look at, and the heal, the MP, AP and range effects.
const DAMAGING: [u32; 17] = [82, 85, 86, 87, 88, 89, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 141];
const HEALING: u32 = 108;
const MP_DRAIN: [u32; 3] = [77, 127, 169];
const AP_DRAIN: [u32; 2] = [84, 101];
const RANGE_DRAIN: [u32; 2] = [116, 320];

/// The spells whose damage does not count for challenge 20 (their damage is a return or a sacrifice).
const ELEMENT_FREE_SPELLS: [u32; 8] = [126, 149, 106, 111, 108, 435, 135, 123];

/// The salt of the draws of the challenges, apart from the other draws of the fight.
const CHALLENGE_SALT: u64 = 0xC4A1_1E49_0000_0007;

/// The state of a challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Alive,
    Won,
    Lost,
}

/// A challenge of the fight and what its rule keeps while the fight goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    pub id: u32,
    pub xp: u32,
    pub drop: u32,
    pub verdict: Verdict,
    /// The fighter a targeting challenge points at (the client draws a mark on its cell).
    pub target: Option<i64>,
    /// The element group of the first damage (challenge 20) or the cell the character started on (challenge 2).
    mark: i64,
    /// Pairs (fighter, value): the target hit and its attacker (45, 46, 38), the turns left of a contamination (47).
    pairs: Vec<(i64, i64)>,
    /// Fighters listed by a rule: killers (42, 44, 46), the target hit first (31).
    list: Vec<i64>,
    /// What each fighter cast (5, 6, 24): (fighter, spell), 0 for the weapon.
    casts: Vec<(i64, u32)>,
}

impl Challenge {
    /// The challenge `id` with its experience and drop percent.
    pub fn new(id: u32, xp: u32, drop: u32) -> Challenge {
        Challenge {
            id,
            xp,
            drop,
            verdict: Verdict::Alive,
            target: None,
            mark: 0,
            pairs: Vec::new(),
            list: Vec::new(),
            casts: Vec::new(),
        }
    }
}

/// What the fight has of challenges. Off until [`Fight::with_challenges`] turns it on (the session turns it on for
/// every fight against a monster group).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Challenges {
    pub enabled: bool,
    /// The table the draw takes from (`desafios.txt`); a fight with none draws nothing.
    pub table: Vec<Row>,
    pub list: Vec<Challenge>,
    /// The shape of the map (width and height) for the distances; the cells of the grid are not kept.
    pub(super) shape: (i32, i32),
    /// What every fighter was at the last look, to read what an action changed.
    seen: BTreeMap<i64, Seen>,
    /// The MP of the fighter whose turn is open when it opened.
    mp_open: i64,
    /// The draws taken, so each takes a new roll.
    draws: u64,
    /// The result was settled (the end of the fight is told once).
    settled: bool,
}

impl Challenges {
    /// Challenges off, for a map of `width` by `height`.
    pub(super) fn on_map(width: i32, height: i32) -> Challenges {
        Challenges { shape: (width, height), ..Challenges::default() }
    }
}

/// What a fighter was at a look: life, AP, MP and the number of its buffs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Seen {
    life: i64,
    ap: i64,
    mp: i64,
    buffs: usize,
}

/// What the conditions of the fight allow (the inputs of [`eligible`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Conditions {
    pub several_foes: bool,
    pub several_allies: bool,
    pub both_sexes: bool,
    pub even_foes: bool,
    pub more_foes: bool,
    /// The template of a boss among the foes, when the table of bosses knows one.
    pub boss: Option<u32>,
    /// The two lowest levels of the allies are more than 10 apart.
    pub level_gap: bool,
    /// A foe stands 5 or more cells from an ally and no template of [`NEAR_TEMPLATES`] is among them.
    pub far_foes: bool,
    /// An ally is of a class whose damage is indirect.
    pub indirect: bool,
    pub solo: bool,
    /// An ally knows spell 367, 373, 101 and 370, in this order (challenges 7, 12, 14 and 15).
    pub spells: [bool; 4],
}

/// Whether challenge `id` (with its condition bits) may be drawn under `c`. The challenges that need a spell (7, 12, 14,
/// 15) are drawn only when an ally of the fight knows it.
pub fn eligible(id: u32, bits: u32, c: &Conditions) -> bool {
    if bits & 1 != 0 && !c.several_foes
        || bits & 2 != 0 && !c.several_allies
        || bits & 4 != 0 && !c.both_sexes
        || bits & 8 != 0 && !c.even_foes
        || bits & 16 != 0 && !c.more_foes
    {
        return false;
    }
    match id {
        7 if !c.spells[0] => return false,
        12 if !c.spells[1] => return false,
        14 if !c.spells[2] => return false,
        15 if !c.spells[3] => return false,
        48 if !c.level_gap => return false,
        5 if c.boss.is_some() => return false,
        36 if !c.far_foes => return false,
        19 if !c.indirect => return false,
        44..=47 if c.solo => return false,
        _ => {}
    }
    c.boss.is_none_or(|b| !BOSS_BANS.iter().any(|(t, bans)| *t == b && bans.contains(&id)))
}

/// The rows of `table` a fight under `c` may draw, in table order.
pub fn eligible_rows(table: &[Row], c: &Conditions) -> Vec<Row> {
    table.iter().copied().filter(|r| eligible(r.0, r.4, c)).collect()
}

/// Draws `count` rows from `rows` (the game's way: a row at random, never twice, and one at most of each group of
/// challenges that cannot go together), with the rolls of `seed`.
pub fn pick(rows: &[Row], count: usize, seed: u64) -> Vec<Row> {
    let mut chosen: Vec<Row> = Vec::new();
    if rows.is_empty() {
        return chosen;
    }
    let groups: [&[u32]; 5] = [&MOVING, &TARGETING, &SPELLS, &KILLERS, &HEALS];
    let mut used = [false; 5];
    let mut tries = 0u64;
    while tries < 100 && chosen.len() < count {
        let row = rows[(roll(seed, tries) % rows.len() as u64) as usize];
        tries += 1;
        if chosen.contains(&row) {
            continue;
        }
        match groups.iter().position(|g| g.contains(&row.0)) {
            Some(g) if used[g] => {}
            Some(g) => {
                used[g] = true;
                chosen.push(row);
            }
            None => chosen.push(row),
        }
    }
    chosen
}

/// What a rule saw happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The turn of a fighter began.
    TurnStart(i64),
    /// The turn of a character ended.
    TurnEnd(i64),
    /// A character walked; `failed` when a tackle stopped it.
    Moved { who: i64, failed: bool },
    /// A cast or a strike was made (`spell` 0 is the weapon).
    Cast { who: i64, spell: u32 },
    /// A fighter lost life, by `by` when the action is known.
    Lost { by: Option<i64>, target: i64 },
    /// A damage effect of a cast hit the targets (the ones that lost life).
    Hit { caster: i64, spell: u32, targets: Vec<i64>, effect: u32 },
    /// A heal effect (108) of a cast raised the life of the targets.
    Healed { caster: i64, targets: Vec<i64> },
    /// An effect took MP (`kind` 0), AP (1) or range (2) from the foes of the caster.
    Drained { caster: i64, kind: u8 },
    /// A fighter died, killed by `killer` when the action is known.
    Died { who: i64, killer: Option<i64> },
}

/// What a rule decides about its challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ruling {
    Keep,
    Win,
    /// Lost, with the fighter named in the message (`Im0188`).
    Lose(Option<i64>),
}

impl Fight {
    /// Turns the challenges on or off: the fight draws one when it starts (see [`Challenges`]).
    pub fn with_challenges(mut self, on: bool) -> Fight {
        self.challenges.enabled = on;
        self
    }

    /// The table the fight draws its challenge from (the rows of `desafios.txt`).
    pub fn with_challenge_table(mut self, table: Vec<Row>) -> Fight {
        self.challenges.table = table;
        self
    }

    /// The experience percent the won challenges add (the sum of their experience, each already with its bonus per monster).
    pub fn challenge_xp(&self) -> u32 {
        self.challenges.list.iter().filter(|c| c.verdict == Verdict::Won).map(|c| c.xp).sum()
    }

    /// The drop percent the won challenges add to the chance of every drop.
    pub fn challenge_drop(&self) -> u32 {
        self.challenges.list.iter().filter(|c| c.verdict == Verdict::Won).map(|c| c.drop).sum()
    }

    fn roll_challenge(&mut self) -> u64 {
        self.challenges.draws += 1;
        roll(self.seed ^ CHALLENGE_SALT, self.challenges.draws)
    }

    /// Whether character `who` knows `spell` and it is not waiting for its cooldown.
    fn can_launch(&self, who: i64, spell: u32) -> bool {
        self.known_spells.get(&who).is_some_and(|k| k.contains(&spell)) && !self.on_cooldown(who, spell)
    }

    fn is_summon(&self, id: i64) -> bool {
        self.fighters.iter().find(|f| f.id == id).is_some_and(|f| f.summoner.is_some() || f.clone)
    }

    /// A monster of the group: team 1, not a summon.
    fn is_mob(&self, id: i64) -> bool {
        self.fighters.iter().find(|f| f.id == id).is_some_and(|f| f.team == 1 && f.template.is_some())
            && !self.is_summon(id)
    }

    fn is_hero_of_team0(&self, id: i64) -> bool {
        self.heroes.contains(&id) && self.fighters.iter().any(|f| f.id == id && f.team == 0) && !self.is_summon(id)
    }

    fn side_of(&self, id: i64) -> Option<u8> {
        self.fighters.iter().find(|f| f.id == id).map(|f| f.team)
    }

    fn level_of(&self, id: i64) -> u32 {
        if let Some(line) = self.hero_lines.get(&id) {
            return u32::try_from(line.level).unwrap_or(0);
        }
        usize::try_from(FIRST_MONSTER_ID - id).ok().and_then(|i| self.foes.get(i)).map_or(0, |(level, _)| *level)
    }

    fn name_of(&self, id: i64) -> String {
        self.hero_lines.get(&id).map(|l| l.name.clone()).unwrap_or_default()
    }

    fn mob_ids(&self, alive_only: bool) -> Vec<i64> {
        self.fighters.iter().filter(|f| self.is_mob(f.id) && (!alive_only || f.life > 0)).map(|f| f.id).collect()
    }

    /// The fighter whose turn is open.
    fn on_turn(&self) -> Option<i64> {
        self.order.get(self.current).copied()
    }

    fn near(&self, a: i64, b: i64) -> bool {
        let shape = Grid { width: self.challenges.shape.0, height: self.challenges.shape.1, cells: Vec::new() };
        match (self.fighters.iter().find(|f| f.id == a), self.fighters.iter().find(|f| f.id == b)) {
            (Some(x), Some(y)) => is_next_to(&shape, x.cell, y.cell),
            _ => false,
        }
    }

    /// The living fighters on the four cells around `who`.
    fn around(&self, who: i64) -> Vec<(i64, u8)> {
        self.fighters
            .iter()
            .filter(|f| f.id != who && f.life > 0 && self.near(who, f.id))
            .map(|f| (f.id, f.team))
            .collect()
    }

    /// The conditions of the fight at its start.
    pub fn challenge_conditions(&self) -> Conditions {
        let allies: Vec<i64> = self.fighters.iter().filter(|f| f.team == 0).map(|f| f.id).collect();
        let foes: Vec<i64> = self.fighters.iter().filter(|f| f.team == 1).map(|f| f.id).collect();
        let sexes: Vec<i32> = allies.iter().filter_map(|id| self.hero_lines.get(id)).map(|l| l.sex).collect();
        let mut levels: Vec<u32> = allies.iter().map(|&id| self.level_of(id)).collect();
        levels.sort_unstable();
        let low = levels.first().copied().unwrap_or(201);
        let second = levels.iter().copied().find(|&l| l > low).unwrap_or(201);
        let shape = Grid { width: self.challenges.shape.0, height: self.challenges.shape.1, cells: Vec::new() };
        let templates: Vec<u32> =
            foes.iter().filter_map(|&id| self.fighters.iter().find(|f| f.id == id)?.template).collect();
        let far = foes.iter().any(|&m| {
            let cell = self.fighters.iter().find(|f| f.id == m).map_or(0, |f| f.cell);
            allies
                .iter()
                .any(|&a| self.fighters.iter().find(|f| f.id == a).is_some_and(|f| shape.distance(f.cell, cell) >= 5))
        }) && !templates.iter().any(|t| NEAR_TEMPLATES.contains(t));
        Conditions {
            several_foes: foes.len() >= 2,
            several_allies: allies.len() >= 2,
            both_sexes: sexes.contains(&0) && sexes.contains(&1),
            even_foes: foes.len() % 2 == 0,
            more_foes: foes.len() >= allies.len(),
            boss: templates.iter().rev().copied().find(|t| BOSS_BANS.iter().any(|(b, _)| b == t)),
            level_gap: allies.len() > 1 && second - low > 10,
            far_foes: far,
            indirect: allies
                .iter()
                .filter_map(|id| self.hero_lines.get(id))
                .any(|l| matches!(l.class, 1 | 2 | 4 | 5 | 10)),
            solo: allies.len() == 1,
            spells: SPELL_CHALLENGES
                .map(|spell| allies.iter().any(|id| self.known_spells.get(id).is_some_and(|k| k.contains(&spell)))),
        }
    }

    /// Draws the challenge of the fight (one) and shows it: `Gd<number>;<has target>;<target>;<xp>;0;<drop>;0;` for each, and
    /// the cell of the target when there is one. Called when the fight starts; a fight against a collector or between
    /// characters has none.
    pub(super) fn begin_challenges(&mut self) -> Vec<ServerMessage> {
        if !self.challenges.enabled
            || self.pvp.is_some()
            || self.collector.is_some()
            || self.prism.is_some()
            || !self.challenges.list.is_empty()
        {
            return Vec::new();
        }
        let rows = eligible_rows(&self.challenges.table, &self.challenge_conditions());
        let seed = self.roll_challenge();
        let foes = self.mob_ids(false).len() as u32;
        for (id, xp, drop, per_mob, _) in pick(&rows, 1, seed) {
            let mut c = Challenge::new(id, xp + per_mob * foes, drop + per_mob * foes);
            self.start_target(&mut c);
            self.challenges.list.push(c);
        }
        self.challenges.seen = self.snapshot();
        let mut out = Vec::new();
        for c in &self.challenges.list {
            let target = c.target.map_or(String::new(), |t| t.to_string());
            out.push(ServerMessage::ChallengeShown {
                challenge: c.id,
                rest: format!("{};{target};{};0;{};0;", u8::from(c.target.is_some()), c.xp, c.drop),
            });
            out.extend(self.point_at(c.target));
        }
        out
    }

    /// The mark on the cell of the target of the challenge `id` (`Gf`), None when the fight has no such challenge or it
    /// points at nobody.
    pub fn challenge_pointer(&self, id: u32) -> Option<ServerMessage> {
        let c = self.challenges.list.iter().find(|c| c.id == id)?;
        self.point_at(c.target)
    }

    fn point_at(&self, target: Option<i64>) -> Option<ServerMessage> {
        let f = self.fighters.iter().find(|f| Some(f.id) == target)?;
        Some(ServerMessage::FighterPointed { fighter: f.id, cell: f.cell as u16 })
    }

    /// The target a challenge points at when the fight starts (3, 4, 32, 35 draw one; 10 the lowest level; 25 the highest).
    fn start_target(&mut self, c: &mut Challenge) {
        let mobs = self.mob_ids(true);
        if mobs.is_empty() {
            return;
        }
        c.target = match c.id {
            3 | 4 | 32 | 35 => Some(mobs[(self.roll_challenge() % mobs.len() as u64) as usize]),
            10 => mobs.iter().copied().min_by_key(|&m| self.level_of(m)),
            25 => mobs.iter().copied().rev().max_by_key(|&m| self.level_of(m)),
            _ => None,
        };
    }

    fn snapshot(&self) -> BTreeMap<i64, Seen> {
        self.fighters.iter().map(|f| (f.id, Seen { life: f.life, ap: f.ap, mp: f.mp, buffs: f.buffs.len() })).collect()
    }

    /// Hands one event to every challenge that is still alive and gives the messages of what they decided.
    pub fn challenge_event(&mut self, event: &Event) -> Vec<ServerMessage> {
        if self.challenges.list.is_empty() {
            return Vec::new();
        }
        let mut list = std::mem::take(&mut self.challenges.list);
        let mut out = Vec::new();
        for c in list.iter_mut().filter(|c| c.verdict == Verdict::Alive) {
            let before = c.target;
            let ruling = self.judge(c, event);
            if c.target != before {
                out.extend(self.point_at(c.target));
            }
            match ruling {
                Ruling::Keep => {}
                Ruling::Win => {
                    c.verdict = Verdict::Won;
                    out.push(ServerMessage::ChallengeResult { challenge: c.id, met: true });
                }
                Ruling::Lose(who) => {
                    c.verdict = Verdict::Lost;
                    out.push(ServerMessage::ChallengeResult { challenge: c.id, met: false });
                    let name = who.map(|w| self.name_of(w)).unwrap_or_default();
                    out.push(ServerMessage::Info { code: "0188".into(), params: Some(name) });
                }
            }
        }
        self.challenges.list = list;
        out
    }

    /// The rule of one challenge for one event.
    fn judge(&self, c: &mut Challenge, e: &Event) -> Ruling {
        let turn = self.on_turn();
        let lose_turn = Ruling::Lose(turn);
        match (c.id, e) {
            // 1: walk, and spend no more than one MP, on every turn
            (1, Event::Moved { failed, .. }) => {
                if *failed || self.challenges.mp_open - self.mp_of(turn) > 1 {
                    return lose_turn;
                }
            }
            (1, Event::TurnEnd(who)) if self.challenges.mp_open - self.mp_of(Some(*who)) <= 0 => {
                return Ruling::Lose(Some(*who));
            }
            // 2: end every turn on the cell the turn began on
            (2, Event::TurnStart(who)) if self.is_hero_of_team0(*who) => c.mark = self.cell_of_id(*who),
            (2, Event::TurnEnd(who)) if self.is_hero_of_team0(*who) && self.cell_of_id(*who) != c.mark => {
                return Ruling::Lose(Some(*who));
            }
            // 3: the first monster to die must be the target
            (3, Event::Died { who, .. }) if self.is_mob(*who) => {
                let Some(target) = c.target else { return Ruling::Keep };
                if self.summoner_of(*who) == Some(target) {
                    return Ruling::Keep;
                }
                c.target = None;
                return if target == *who { Ruling::Win } else { lose_turn };
            }
            // 4: the target must not die before the last foe
            (4, Event::Died { who, .. }) if self.is_mob(*who) && c.target == Some(*who) && self.outcome().is_none() => {
                return lose_turn;
            }
            // 5 and 6: no cast twice by one fighter in the fight (5) or in one turn (6)
            (5 | 6, Event::Cast { who, spell }) if self.is_hero_of_team0(*who) => {
                if c.casts.contains(&(*who, *spell)) {
                    return lose_turn;
                }
                c.casts.push((*who, *spell));
            }
            (6, Event::TurnStart(_)) => c.casts.clear(),
            // 8: walk without a tackle and end every turn without MP
            (8, Event::Moved { failed: true, .. }) => return lose_turn,
            // 7, 12 and 15: a turn that ends with the spell known and ready is lost
            (7 | 12 | 15, Event::TurnEnd(who)) if self.is_hero_of_team0(*who) => {
                let spell = SPELL_CHALLENGES[if c.id == 7 {
                    0
                } else if c.id == 12 {
                    1
                } else {
                    3
                }];
                if self.can_launch(*who, spell) {
                    return Ruling::Lose(Some(*who));
                }
            }
            // 14: the spell was ready at the start of the turn and was not cast
            (14, Event::TurnStart(who)) if self.is_hero_of_team0(*who) => {
                c.mark = i64::from(self.can_launch(*who, SPELL_CHALLENGES[2]));
            }
            (14, Event::Cast { who, spell: 101 }) if self.is_hero_of_team0(*who) => c.mark = 0,
            (14, Event::TurnEnd(who)) if self.is_hero_of_team0(*who) && c.mark == 1 => {
                return Ruling::Lose(Some(*who));
            }
            (8, Event::TurnEnd(who)) if self.mp_of(Some(*who)) != 0 => return Ruling::Lose(Some(*who)),
            // 9: no spell, only the weapon; 11: no weapon
            (9, Event::Cast { who, spell }) if *spell != 0 && self.is_hero_of_team0(*who) => return lose_turn,
            (11, Event::Cast { who, spell: 0 }) if self.is_hero_of_team0(*who) => return lose_turn,
            // 10: kill the lowest level first
            (10, Event::Died { who, .. }) if self.is_mob(*who) => {
                let Some(target) = c.target else { return Ruling::Keep };
                let (low, level) = (self.level_of(target), self.level_of(*who));
                if target != *who && low != level {
                    if level > low {
                        return lose_turn;
                    }
                } else if let Some(next) =
                    self.mob_ids(true).into_iter().filter(|&m| m != *who).min_by_key(|&m| self.level_of(m))
                {
                    c.target = Some(next);
                }
            }
            // 17: no character loses life
            (17, Event::Lost { target, .. }) if self.is_hero_of_team0(*target) => return Ruling::Lose(Some(*target)),
            // 18: no heal on an ally
            (18, Event::Healed { caster, targets })
                if self.is_hero_of_team0(*caster) && targets.iter().any(|t| self.side_of(*t) == Some(0)) =>
            {
                return Ruling::Lose(Some(*caster));
            }
            // 19: no foe killed by a cast of the character (only the indirect damage may kill)
            (19, Event::Died { who, killer: Some(k) })
                if self.is_mob(*who) && self.is_hero_of_team0(*k) && Some(*k) == turn =>
            {
                return Ruling::Lose(Some(*k));
            }
            // 20: damage of one element only (the four elements and the neutral, steals with their element)
            (20, Event::Hit { caster, spell, effect, .. })
                if self.is_hero_of_team0(*caster) && *effect != 141 && !ELEMENT_FREE_SPELLS.contains(spell) =>
            {
                if c.mark == 0 {
                    c.mark = i64::from(*effect);
                } else if c.mark != i64::from(*effect) {
                    let (a, b) = (element_group(c.mark as u32), element_group(*effect));
                    if a.is_none() || a != b {
                        return Ruling::Lose(Some(*caster));
                    }
                }
            }
            // 21, 22, 23: no MP, AP or range taken from a foe
            (21, Event::Drained { caster, kind: 0 })
            | (22, Event::Drained { caster, kind: 1 })
            | (23, Event::Drained { caster, kind: 2 }) => return Ruling::Lose(Some(*caster)),
            // 24: one spell only per fighter (the weapon is not one)
            (24, Event::Cast { who, spell }) if *spell != 0 && self.is_hero_of_team0(*who) => {
                if !c.casts.contains(&(*who, *spell)) && c.casts.iter().any(|(w, _)| w == who) {
                    return lose_turn;
                }
                c.casts.push((*who, *spell));
            }
            // 25: kill the highest level first
            (25, Event::Died { who, killer }) if self.is_mob(*who) => {
                let Some(target) = c.target else { return Ruling::Keep };
                if killer.is_some_and(|k| k != *who && self.side_of(k) == Some(1)) {
                    return Ruling::Keep;
                }
                if target != *who {
                    if self.level_of(*who) < self.level_of(target) {
                        return lose_turn;
                    }
                } else if let Some(next) =
                    self.mob_ids(true).into_iter().filter(|&m| m != *who).max_by_key(|&m| self.level_of(m))
                {
                    c.target = Some(next);
                }
            }
            // 28 and 29: no foe killed by a man (28) or by a woman (29)
            (28 | 29, Event::Died { who, killer: Some(k) })
                if self.is_mob(*who)
                    && *k != *who
                    && self.hero_lines.get(k).is_some_and(|l| l.sex == if c.id == 28 { 0 } else { 1 }) =>
            {
                return lose_turn;
            }
            // 30 and 48: the killer must not be above the lowest level of the group
            (30 | 48, Event::Died { who, killer: Some(k) }) if self.is_mob(*who) && *k != *who => {
                let low = self.mob_ids(false).iter().map(|&m| self.level_of(m)).min().unwrap_or(5000);
                if self.level_of(*k) > low {
                    return lose_turn;
                }
            }
            // 31: all the damage of the characters on one foe, and that foe must be the one killed
            (31, Event::Lost { by: Some(by), target })
                if self.is_hero_of_team0(*by) && self.side_of(*target) == Some(1) =>
            {
                if c.list.is_empty() {
                    c.list.push(*target);
                } else if !c.list.contains(target) {
                    return Ruling::Lose(Some(*by));
                }
            }
            (31, Event::Died { who, killer: Some(k) })
                if self.is_mob(*who) && *k != *who && self.is_hero_of_team0(*k) =>
            {
                if c.list.contains(who) {
                    c.list.clear();
                } else {
                    return Ruling::Lose(Some(*k));
                }
            }
            // 32 and 34: damage only the target (32: drawn at the start, 34: drawn again at each character turn)
            (32 | 34, Event::Hit { caster, targets, .. }) if self.is_hero_of_team0(*caster) => {
                if targets.iter().any(|t| self.side_of(*t) == Some(1) && c.target != Some(*t)) {
                    return Ruling::Lose(Some(*caster));
                }
            }
            (32, Event::Died { who, .. }) if c.target == Some(*who) => return Ruling::Win,
            (34, Event::TurnStart(who)) if self.side_of(*who) == Some(0) && !self.is_summon(*who) => {
                let mobs = self.mob_ids(true);
                if !mobs.is_empty() {
                    let k = 1000 + u64::from(self.actions);
                    c.target = Some(mobs[(roll(self.seed ^ CHALLENGE_SALT, k) % mobs.len() as u64) as usize]);
                }
            }
            (34, Event::Died { .. }) => c.target = None,
            // 33 and 49: no character dies
            (33 | 49, Event::Died { who, .. }) if self.is_hero_of_team0(*who) => return lose_turn,
            // 35: kill the foes in the order the game lists them, one target after the other
            (35, Event::Died { who, .. }) if self.is_mob(*who) => {
                let Some(target) = c.target else { return Ruling::Keep };
                if target != *who {
                    return lose_turn;
                }
                c.target = self.order.iter().copied().find(|&m| m != *who && self.is_mob(m) && self.alive(m));
            }
            // 36: end the turn next to a foe; 37: next to an ally; 39: with no ally next; 40: with no foe next
            (36 | 37 | 39 | 40, Event::TurnEnd(who)) => {
                let team = self.side_of(*who);
                let around = self.around(*who);
                let foe = around.iter().any(|(_, t)| Some(*t) != team);
                let ally = around.iter().any(|(_, t)| Some(*t) == team);
                let broken = match c.id {
                    36 => !foe,
                    37 => !ally,
                    39 => ally,
                    _ => foe,
                };
                if broken {
                    return Ruling::Lose(Some(*who));
                }
            }
            // 38: a foe hit must be dead before its turn; the one that hit it loses otherwise
            (38, Event::Hit { caster, targets, .. }) if self.is_hero_of_team0(*caster) => {
                for t in targets.iter().filter(|t| self.side_of(**t) == Some(1)) {
                    if !c.pairs.iter().any(|(f, _)| f == t) {
                        c.pairs.push((*t, *caster));
                    }
                }
            }
            (38, Event::TurnStart(who)) if self.side_of(*who) == Some(1) => {
                if let Some(&(_, by)) = c.pairs.iter().find(|(f, _)| f == who) {
                    if self.alive(*who) && self.fighters.iter().any(|f| f.id == *who && f.life != f.max_life) {
                        return Ruling::Lose(Some(by));
                    }
                }
            }
            // 41: end every turn with no AP left
            (41, Event::TurnEnd(who)) if self.ap_of(*who) != 0 && !self.buff_active(*who, 168) => {
                return Ruling::Lose(Some(*who));
            }
            // 42: the foes die in pairs inside a turn
            (42, Event::Died { who, killer: Some(k) }) if self.is_mob(*who) && !self.is_summon(*k) => c.list.push(*k),
            (42, Event::TurnEnd(who)) => {
                let odd = c.list.len() % 2 == 1;
                c.list.clear();
                if odd {
                    return Ruling::Lose(Some(*who));
                }
            }
            // 43: no heal on oneself
            (43, Event::Healed { caster, targets }) if self.is_hero_of_team0(*caster) && targets.contains(caster) => {
                return Ruling::Lose(Some(*caster));
            }
            // 45: each foe is hit by one character only; 46: also killed by it
            (45 | 46, Event::Hit { caster, targets, .. }) if self.is_hero_of_team0(*caster) => {
                for t in targets.iter().filter(|t| self.side_of(**t) == Some(1) && (c.id == 45 || self.is_mob(**t))) {
                    match c.pairs.iter().find(|(f, _)| f == t) {
                        None => c.pairs.push((*t, *caster)),
                        Some(&(_, by)) if by != *caster => return Ruling::Lose(Some(*t)),
                        Some(_) => {}
                    }
                }
            }
            (44 | 46, Event::Died { who, killer: Some(k) }) if self.is_mob(*who) && *k != *who => c.list.push(*k),
            (44, Event::Died { who, .. }) if self.is_hero_of_team0(*who) && !c.list.contains(who) => {
                return Ruling::Lose(Some(*who));
            }
            // 47: a character hurt must be healed within three of its turns
            (47, Event::Lost { target, .. }) if self.is_hero_of_team0(*target) => {
                let hurt = self.fighters.iter().any(|f| f.id == *target && f.life != f.max_life);
                if hurt && !c.pairs.iter().any(|(f, _)| f == target) {
                    c.pairs.push((*target, 3));
                }
            }
            (47, Event::TurnStart(who)) if self.is_hero_of_team0(*who) => {
                if let Some(entry) = c.pairs.iter_mut().find(|(f, _)| f == who) {
                    if entry.1 <= 1 {
                        return Ruling::Lose(Some(*who));
                    }
                    entry.1 -= 1;
                }
            }
            _ => {}
        }
        Ruling::Keep
    }

    fn mp_of(&self, id: Option<i64>) -> i64 {
        id.and_then(|i| self.fighters.iter().find(|f| f.id == i)).map_or(0, |f| f.mp)
    }

    fn ap_of(&self, id: i64) -> i64 {
        self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.ap)
    }

    fn cell_of_id(&self, id: i64) -> i64 {
        self.fighters.iter().find(|f| f.id == id).map_or(-1, |f| i64::from(f.cell))
    }

    fn summoner_of(&self, id: i64) -> Option<i64> {
        self.fighters.iter().find(|f| f.id == id).and_then(|f| f.summoner)
    }

    /// What changed since the last look, as events: life lost, deaths, and with `acting` (the caster, the key of its
    /// cast and the effects of the cast) the damage, heal and drain effects that touched a fighter.
    fn read_changes(&mut self, acting: Option<(i64, u32, &[u32])>) -> Vec<Event> {
        let now = self.snapshot();
        let before = std::mem::replace(&mut self.challenges.seen, now.clone());
        let mut events = Vec::new();
        let by = acting.map(|a| a.0);
        let mut lost = Vec::new();
        let mut gained = Vec::new();
        let mut taken = [false; 3];
        for (id, n) in &now {
            let Some(b) = before.get(id) else { continue };
            if n.life < b.life {
                lost.push(*id);
                events.push(Event::Lost { by, target: *id });
            } else if n.life > b.life {
                gained.push(*id);
            }
            if let Some(caster) = by {
                let foe = self.side_of(*id).is_some_and(|t| Some(t) != self.side_of(caster));
                if foe && (n.mp < b.mp || n.buffs > b.buffs) {
                    taken[0] = true;
                }
                if foe && (n.ap < b.ap || n.buffs > b.buffs) {
                    taken[1] = true;
                }
                if foe && n.buffs > b.buffs {
                    taken[2] = true;
                }
            }
        }
        if let Some((caster, spell, effects)) = acting {
            for &effect in effects.iter().filter(|e| DAMAGING.contains(e)) {
                if !lost.is_empty() {
                    events.push(Event::Hit { caster, spell, targets: lost.clone(), effect });
                }
            }
            if effects.contains(&HEALING) && !gained.is_empty() {
                events.push(Event::Healed { caster, targets: gained });
            }
            for (kind, list) in [(0u8, &MP_DRAIN[..]), (1, &AP_DRAIN[..]), (2, &RANGE_DRAIN[..])] {
                if taken[kind as usize] && effects.iter().any(|e| list.contains(e)) {
                    events.push(Event::Drained { caster, kind });
                }
            }
        }
        for (id, n) in &now {
            if before.get(id).is_some_and(|b| b.life > 0) && n.life <= 0 {
                events.push(Event::Died { who: *id, killer: by.filter(|k| k != id) });
            }
        }
        events
    }

    /// Looks at what changed and hands it to the challenges (see [`Fight::read_changes`]).
    pub(super) fn observe(&mut self, acting: Option<(i64, u32, &[u32])>) -> Vec<ServerMessage> {
        if self.challenges.list.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let Some((who, spell, _)) = acting {
            out.extend(self.challenge_event(&Event::Cast { who, spell }));
        }
        for event in self.read_changes(acting) {
            out.extend(self.challenge_event(&event));
        }
        out
    }

    /// The turn of `id` opens: the MP it has to spend is kept, and the challenges hear it.
    pub(super) fn challenges_turn_start(&mut self, id: i64) -> Vec<ServerMessage> {
        if self.challenges.list.is_empty() {
            return Vec::new();
        }
        let mut out = self.observe(None);
        self.challenges.mp_open = self.mp_of(Some(id));
        if !self.is_summon(id) {
            out.extend(self.challenge_event(&Event::TurnStart(id)));
        }
        out
    }

    /// The turn of the character `id` ends.
    pub(super) fn challenges_turn_end(&mut self, id: i64) -> Vec<ServerMessage> {
        if self.challenges.list.is_empty() {
            return Vec::new();
        }
        let mut out = self.observe(None);
        out.extend(self.challenge_event(&Event::TurnEnd(id)));
        out
    }

    /// When the fight is over, settles every challenge still alive: it holds, except 44 and 46 when a character killed
    /// nothing. Told once.
    pub(super) fn challenges_settle(&mut self) -> Vec<ServerMessage> {
        if self.challenges.list.is_empty() || self.challenges.settled || self.outcome().is_none() {
            return Vec::new();
        }
        self.challenges.settled = true;
        let mut out = self.observe(None);
        let mut list = std::mem::take(&mut self.challenges.list);
        for c in list.iter_mut().filter(|c| c.verdict == Verdict::Alive) {
            let idle = matches!(c.id, 44 | 46)
                .then(|| self.heroes.iter().copied().find(|h| self.is_hero_of_team0(*h) && !c.list.contains(h)))
                .flatten();
            match idle {
                Some(who) => {
                    c.verdict = Verdict::Lost;
                    out.push(ServerMessage::ChallengeResult { challenge: c.id, met: false });
                    out.push(ServerMessage::Info { code: "0188".into(), params: Some(self.name_of(who)) });
                }
                None => {
                    c.verdict = Verdict::Won;
                    out.push(ServerMessage::ChallengeResult { challenge: c.id, met: true });
                }
            }
        }
        self.challenges.list = list;
        out
    }

    /// A cast of spell `spell` (0 for the weapon) at `cell`, with the challenges watching it. `effects` are the effect
    /// numbers of the level cast.
    pub fn cast_watched(
        &mut self,
        hero: i64,
        grid: &Grid,
        spell: u32,
        cell: i32,
        table: &SpellTable,
        known: &[Starting],
    ) -> Vec<ServerMessage> {
        if self.challenges.list.is_empty() {
            return self.cast(hero, grid, spell, cell, table, known);
        }
        let effects: Vec<u32> = known
            .iter()
            .find(|k| k.spell == spell)
            .and_then(|k| table.level(spell, k.level))
            .map(|l| l.effects.iter().map(|e| e.id).collect())
            .unwrap_or_default();
        self.watched(hero, spell, effects, |fight| fight.cast(hero, grid, spell, cell, table, known))
    }

    /// A weapon strike at `cell`, with the challenges watching it.
    pub fn strike_watched(&mut self, hero: i64, grid: &Grid, cell: i32, table: &SpellTable) -> Vec<ServerMessage> {
        if self.challenges.list.is_empty() {
            return self.strike(hero, grid, cell, table);
        }
        let effects: Vec<u32> =
            self.weapons.get(&hero).map_or_else(Vec::new, |w| w.effects.iter().map(|e| e.id).collect());
        self.watched(hero, 0, effects, |fight| fight.strike(hero, grid, cell, table))
    }

    fn watched(
        &mut self,
        hero: i64,
        key: u32,
        effects: Vec<u32>,
        act: impl FnOnce(&mut Fight) -> Vec<ServerMessage>,
    ) -> Vec<ServerMessage> {
        let mut out = self.observe(None);
        let started = self.actions;
        let mut done = act(self);
        if self.actions != started {
            done.extend(self.observe(Some((hero, key, &effects))));
        } else {
            done.extend(self.observe(None));
        }
        done.extend(self.challenges_settle());
        out.append(&mut done);
        out
    }

    /// A walk of the character, with the challenges watching it: a walk a tackle stopped is a failed one.
    pub fn walk_watched(&mut self, hero: i64, grid: &Grid, path: &MovePath) -> Vec<ServerMessage> {
        if self.challenges.list.is_empty() {
            return self.walk(hero, grid, path);
        }
        let mut out = self.observe(None);
        let from = self.cell_of(hero);
        let mut done = self.walk(hero, grid, path);
        if done.first() != Some(&ServerMessage::ActionRefused) {
            let failed = self.cell_of(hero) == from;
            done.extend(self.challenge_event(&Event::Moved { who: hero, failed }));
            done.extend(self.observe(None));
            done.extend(self.challenges_settle());
        }
        out.append(&mut done);
        out
    }
}

/// The element group of a damage effect (the steal, the direct damage and the fixed one of the same element go together):
/// 0 water, 1 earth, 2 air, 3 fire, 4 neutral.
fn element_group(effect: u32) -> Option<u8> {
    match effect {
        85 | 91 | 96 => Some(0),
        86 | 92 | 97 => Some(1),
        87 | 93 | 98 => Some(2),
        88 | 94 | 99 => Some(3),
        89 | 95 | 100 => Some(4),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
