//! Helpers shared by the tests of the fight modules.

use crate::fight::*;
use crate::monsters::Look;
use retro_game::grid::{Grid, GridCell};

/// The character of the end-of-fight tests: level 4, 100 experience at its level start, 500 at the next one.
pub(super) fn who() -> Who {
    Who { name: "Prova".into(), figure: 21, level: 4, xp_min: 100, xp: 250, xp_max: 500 }
}

pub(super) fn grid() -> Grid {
    Grid { width: 15, height: 17, cells: vec![GridCell { active: true, movement: 2, ..Default::default() }; 510] }
}

/// Placement cells of the open grid: every cell but the edge.
pub(super) fn cells() -> Vec<i32> {
    placement_cells(&grid(), |_| false)
}

/// Invented sheets (not the data of the dump): monster 9001 (life 50, initiative 10) and 9002 (life 60, initiative 5),
/// neither with spells.
pub(super) fn members() -> Vec<(u32, u8, Sheet)> {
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
pub(super) fn hero() -> Hero {
    Hero {
        life: 50,
        max_life: 50,
        ap: 6,
        mp: 3,
        prospecting: 100,
        stats: FightStats::default(),
        class_mods: Vec::new(),
        weapon: None,
        line: HeroLine::default(),
    }
}

/// A started fight whose monsters know spell 7, a melee spell of 4 neutral damage for 3 AP, and its table.
pub(super) fn started_with_a_melee_spell() -> (Grid, Fight, SpellTable) {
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
pub(super) fn started() -> (Grid, Fight) {
    let g = grid();
    let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
    fight.set_ready(1, true);
    (g, fight)
}

/// A cell next to `from` in the fight grid.
pub(super) fn next_to(g: &Grid, from: i32) -> i32 {
    g.neighbor(from, 1, true)
}

pub(super) fn set_cell(fight: &mut Fight, id: i64, cell: i32) {
    fight.fighters.iter_mut().find(|f| f.id == id).unwrap().cell = cell;
}

/// A direct hit without the reacting buffs: the damage of the roll, then the life taken (what the test needs).
pub(super) fn hit_of(fight: &mut Fight, caster: i64, target: i64, effect: u32, roll: i64) {
    let (raw, _) = fight.damage_before_hit(caster, target, effect, roll);
    fight.take_life(target, raw);
}

pub(super) fn set_life(fight: &mut Fight, id: i64, life: i64) {
    fight.fighters.iter_mut().find(|f| f.id == id).unwrap().life = life;
}

/// The `GA;102` of a refused cast with a message (spec 43, launch rules): the caster's AP change of `-0`.
pub(super) fn zero_ap(caster: i64) -> ServerMessage {
    ServerMessage::GameAction { action: None, kind: 102, fields: vec![caster.to_string(), format!("{caster},-0")] }
}

pub(super) fn life_of(fight: &Fight, id: i64) -> i64 {
    fight.fighters.iter().find(|f| f.id == id).unwrap().life
}

pub(super) const MONSTER: i64 = FIRST_MONSTER_ID;

/// The character's walk of one step to the cell `next_to` names, and the foe `foe` on the diagonal `d` of cell 200.
pub(super) fn walk_next_to_foe(foe_agility: i64, d: u8) -> (Grid, Fight, MovePath) {
    let (g, mut fight) = started();
    let foe = FIRST_MONSTER_ID;
    set_cell(&mut fight, foe, g.neighbor(200, d, false));
    fight.fighters.iter_mut().find(|f| f.id == foe).unwrap().stats =
        FightStats::default().with(crate::items::effect::AGILITY, foe_agility);
    let path = compress(&g, 200, &[next_to(&g, 200)], true).unwrap();
    (g, fight, path)
}

/// A monster on the neighbour 3 of the character's cell (200), with the agility `walker` and the character's agility
/// `foe`; returns the grid, the fight, the monster's cell and a free cell next to the monster, away from the character.
pub(super) fn monster_next_to_hero(walker: i64, foe: i64) -> (Grid, Fight, i32, i32) {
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

pub(super) fn monster_tackle_packet(kind: i32, text: &str) -> ServerMessage {
    ServerMessage::GameAction { action: None, kind, fields: vec![MONSTER.to_string(), text.to_owned()] }
}

/// A spell table with the carry (50), the throw (51) and the take of a state (951, state 3) on spells 50, 51 and 52.
pub(super) fn carry_table() -> SpellTable {
    SpellTable::parse(
        "50:1:2:1:3:0:50,0,0,0,0,0,0d0+0\n51:1:2:1:3:0:51,0,0,0,0,0,0d0+0\n52:1:2:1:3:0:951,0,0,3,0,0,0d0+0\n",
    )
    .unwrap()
}

pub(super) fn carry_known() -> [Starting; 3] {
    [
        Starting { spell: 50, level: 1, place: 1 },
        Starting { spell: 51, level: 1, place: 2 },
        Starting { spell: 52, level: 1, place: 3 },
    ]
}

/// The position of `msg` in `out`, or a panic that prints `out`.
pub(super) fn position_in(out: &[ServerMessage], msg: &ServerMessage) -> usize {
    out.iter().position(|m| m == msg).unwrap_or_else(|| panic!("{msg:?} not in {out:?}"))
}

pub(super) fn carry_packets(caster: i64, target: i64, n: u32, on: bool) -> (ServerMessage, ServerMessage) {
    (
        game(Some(n), FightAction::State { caster, target: caster, state: CARRIER_STATE, on }),
        game(Some(n), FightAction::State { caster: target, target, state: CARRIED_STATE, on }),
    )
}

/// A damage effect of `damage` (the draw is its minimum when it has no dice).
pub(super) fn damage_effect(damage: i64) -> crate::spells::Effect {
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

pub(super) fn walk_to(g: &Grid, from: i32, to: i32) -> MovePath {
    compress(g, from, &[to], true).unwrap()
}

/// The melee spell 7 of [`started_with_a_melee_spell`] with a failure rate of `failure` and a critical rate of
/// `critical` (1 always fires); its critical effect is 10 of damage against the normal 4.
pub(super) fn monster_table(failure: u32, critical: u32) -> SpellTable {
    SpellTable::parse("7:1:3:1:1:0:100,4,4\n")
        .unwrap()
        .with_types("7:0\n")
        .unwrap()
        .with_criticals(&format!("7:1:{critical}:{failure}:0:0:-:-:100,10,10\n"))
        .unwrap()
}

/// A spell (id 30, level 1) that costs 2 AP and reaches cells 1 to 2 away.
pub(super) fn reach_table() -> SpellTable {
    SpellTable::parse("30:1:2:1:2:0:118,5,5,3,100,0d0+0\n").unwrap()
}

/// The first free walkable cell at distance `d` from `to`, not on a living fighter.
pub(super) fn free_cell_at(g: &Grid, fight: &Fight, to: i32, d: i32) -> i32 {
    let taken: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).collect();
    (0..560).find(|&c| g.walkable(c, true) && !taken.contains(&c) && g.distance(c, to) == d).unwrap()
}

pub(super) fn set_mp_ap(fight: &mut Fight, id: i64, mp: i64, ap: i64) {
    let f = fight.fighters.iter_mut().find(|f| f.id == id).unwrap();
    f.mp = mp;
    f.ap = ap;
}

/// The IA 102 monster's spells: 40 is a buff of 3 turns, 41 a heal of 10, both cost 2 AP and reach cells 1 to 2 away.
pub(super) fn ia102_table() -> SpellTable {
    SpellTable::parse("40:1:2:1:2:0:118,5,5,3,100,0d0+0\n41:1:2:1:2:0:108,10,10,0,100,0d0+0\n")
        .unwrap()
        .with_types("40:1\n41:3\n")
        .unwrap()
}

/// Makes the first monster a IA 102 monster with its two spells.
pub(super) fn make_ia102(fight: &mut Fight) {
    let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    f.ia = IA_102;
    f.spells = vec![(40, 1), (41, 1)];
}

/// The cell `steps` cells away from `from` in the diagonal direction `d` (the test grid has no walls).
pub(super) fn along(g: &Grid, from: i32, d: u8, steps: u32) -> i32 {
    (0..steps).fold(from, |c, _| g.neighbor(c, d, true))
}

/// The table of a spell 7 (AP 3) with the range `min..max`, the line of sight flag and the launch fields.
pub(super) fn launch_table(range: (i32, i32), sight: u8, launch: &str) -> SpellTable {
    let base = format!("7:1:3:{}:{}:{sight}:-\n", range.0, range.1);
    // `launch` is line:per_turn:per_target:cooldown:modifiable_range
    let f: Vec<&str> = launch.split(':').collect();
    let targets = format!("7:1:-:-:{}:0:{}:{}:{}:{}\n", f[0], f[1], f[2], f[3], f[4]);
    SpellTable::parse(&base).unwrap().with_targets(&targets).unwrap()
}

/// The test fight with the sight of every cell open (the test grid blocks it).
pub(super) fn open_sight() -> (Grid, Fight) {
    let (mut g, fight) = started();
    for c in &mut g.cells {
        c.free_sight = true;
    }
    (g, fight)
}

pub(super) fn cast_7(fight: &mut Fight, g: &Grid, table: &SpellTable, cell: i32) -> Vec<ServerMessage> {
    fight.cast(1, g, 7, cell, table, &[Starting { spell: 7, level: 1, place: 1 }])
}

/// A damage spell (7, level 1, 4 life, range 1 to 3, no sight) with the failure of `rate` (1 always fails) and the
/// flag that ends the turn; its criticals are not given.
pub(super) fn failing_table(rate: u32, ends_turn: u8) -> SpellTable {
    SpellTable::parse("7:1:3:1:3:0:100,4,4\n")
        .unwrap()
        .with_criticals(&format!("7:1:0:{rate}:{ends_turn}:0:-:-:-\n"))
        .unwrap()
}

/// The damage spell 7 with a critical rate of 1 (a character's rate is then 2: half of the casts), its critical
/// effect 100 of 10 against 4 for the normal one, and a sprite and infos on its level.
pub(super) fn critical_table(sprite: i32, infos: &str) -> SpellTable {
    SpellTable::parse("7:1:3:1:3:0:100,4,4\n")
        .unwrap()
        .with_criticals(&format!("7:1:1:0:0:{sprite}:{infos}:-:100,10,10\n"))
        .unwrap()
}

/// The monster of the test fight with the damage spells 7 and 8 (AP 2) and the table of their launch fields.
pub(super) fn monster_with_two_spells(launch: &str) -> (Grid, Fight, SpellTable) {
    let (g, mut fight) = started();
    let table = SpellTable::parse("7:1:2:1:1:0:100,4,4\n8:1:2:1:1:0:100,3,3\n").unwrap();
    let table = table.with_targets(launch).unwrap();
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.spells = vec![(7, 1), (8, 1)];
    m.ap = 6;
    (g, fight, table)
}

/// The first of the spells 7 and 8 (in that order) that the launch rules accept on `cell` for `MONSTER` (spec 44 §29).
pub(super) fn first_launchable(fight: &Fight, table: &SpellTable, cell: i32) -> Option<u32> {
    [7u32, 8]
        .into_iter()
        .find(|&spell| table.level(spell, 1).is_some_and(|l| fight.monster_may_launch(MONSTER, spell, l, Some(cell))))
}

pub(super) fn buffing_monster(fight: &mut Fight, ia: u8) -> SpellTable {
    let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    f.ia = ia;
    f.spells = vec![(9, 1)];
    SpellTable::parse("9:1:2:0:0:0:118,5,5,3,100,0d0+0\n").unwrap().with_types("9:1\n").unwrap()
}

/// A table with the attack `11` (type 0, reach 1, 2 AP, 4 damage) and the buff `9` (type 1, range 0, 2 AP).
pub(super) fn ia_1_table() -> SpellTable {
    SpellTable::parse(
        "9:1:2:0:0:0:118,5,5,3,100,0d0+0\n\
         11:1:2:1:1:0:100,4,4,0,100,0d0+0\n",
    )
    .unwrap()
    .with_types("9:1\n11:0\n")
    .unwrap()
}

/// Puts the monster `MONSTER` to play with the spells `spells` as IA 1.
pub(super) fn ia_1_monster(fight: &mut Fight, spells: Vec<(u32, u8)>) {
    let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    monster.ia = 1;
    monster.spells = spells;
}

/// Puts the monster `MONSTER` to play with the spells `spells` as IA 2 (spec 44 §32).
pub(super) fn ia_2_monster(fight: &mut Fight, spells: Vec<(u32, u8)>, ap: i64, mp: i64) {
    let monster = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    monster.ia = 2;
    monster.spells = spells;
    // the turn start gives the points of the maximum (plus the buffs), so the maximum is set
    monster.max_ap = ap;
    monster.max_mp = mp;
}

/// A monster of the test fight with the summon spell `9` (effect 181 of monster 39 or 40, grade 1 or 2, one AP,
/// reach 0 to 30) and the AI `ia`; the summon sheets are the test sheet.
pub(super) fn summoning_monster(fight: &mut Fight, ia: u8) -> SpellTable {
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

/// A clone of the character on a free cell three steps from the monster, with the monster as its nearest foe.
pub(super) fn clone_three_steps_from_the_monster(g: &Grid, fight: &mut Fight) -> (i64, i32) {
    let mon = fight.cell_of(MONSTER);
    let free =
        cells().into_iter().find(|&c| g.distance(c, mon) == 3 && fight.fighters.iter().all(|f| f.cell != c)).unwrap();
    let id = fight.clone_hero(1, free).expect("cloned");
    (id, free)
}

/// The AP the fighter `id` has (the test reads it from the fight).
pub(super) fn ap_of(fight: &Fight, id: i64) -> i64 {
    fight.fighters.iter().find(|f| f.id == id).unwrap().ap
}

pub(super) fn mp_of(fight: &Fight, id: i64) -> i64 {
    fight.fighters.iter().find(|f| f.id == id).unwrap().mp
}

/// The (effect, value, turns) of the first buff of `effect` on fighter `id`.
pub(super) fn mp_buffs_effect(fight: &Fight, id: i64, effect: u32) -> Option<(u32, i64, i32)> {
    mp_buffs(fight, id).into_iter().find(|b| b.0 == effect)
}

pub(super) fn mp_buffs(fight: &Fight, id: i64) -> Vec<(u32, i64, i32)> {
    let f = fight.fighters.iter().find(|f| f.id == id).unwrap();
    f.buffs.iter().map(|b| (b.effect, b.value, b.turns)).collect()
}

/// The cell next to `from` in the direction `d` of the fight grid (the test grid has no walls).
pub(super) fn step(g: &Grid, from: i32, d: u8) -> i32 {
    g.neighbor(from, d, true)
}

/// Links `carrier` to `carried` as a carry (spec 47 §24) does: both states and the link, nothing sent.
pub(super) fn link_carry(fight: &mut Fight, carrier: i64, carried: i64) {
    let c = fight.fighters.iter_mut().find(|f| f.id == carrier).unwrap();
    c.carrying = Some(carried);
    c.states.insert(CARRIER_STATE, 1);
    let d = fight.fighters.iter_mut().find(|f| f.id == carried).unwrap();
    d.carried_by = Some(carrier);
    d.states.insert(CARRIED_STATE, 1);
}

/// Gives the fighter `id` the rooted state (6) with two turns, as a 950 put would (spec 47 §10).
pub(super) fn root(fight: &mut Fight, id: i64) {
    fight.fighters.iter_mut().find(|f| f.id == id).unwrap().states.insert(ROOTED_STATE, 2);
}

/// The states of the monster (number and turns), and whether it has a 950 buff.
pub(super) fn monster_states(fight: &Fight) -> (Vec<(i64, i32)>, bool) {
    let m = fight.fighters.iter().find(|f| f.id == MONSTER).unwrap();
    (m.states.iter().map(|(s, t)| (*s, *t)).collect(), m.buffs.iter().any(|b| b.effect == 950))
}

/// A monster with `life` out of 50 (the fixture's monsters have 50 at most).
pub(super) fn monster_with_life(fight: &mut Fight, life: i64) {
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.max_life = 50;
    m.life = life;
}

/// The line of the effect 79 with the damage factor `dom`, the heal factor `heal` and the heal chance `chance`.
pub(super) fn line_79(dom: i64, heal: i64, chance: i64) -> Effect {
    Effect { turns: 3, third: chance, ..Effect::new(79, dom, heal) }
}

/// The line of the effect 788 for characteristic `stat`, with the cap `max` and 4 turns.
pub(super) fn line_788(stat: i64, max: i64) -> Effect {
    Effect { turns: 4, ..Effect::new(788, stat, max) }
}

/// Two characters (1 and 2) in a fight that started: the first one plays first.
pub(super) fn started_two() -> (Grid, Fight) {
    let g = grid();
    let mut fight = Fight::new(&g, 1, 200, 150, hero(), &members(), &cells()).unwrap();
    assert!(fight.join_hero(2, hero()).is_some());
    fight.set_ready(1, true);
    fight.set_ready(2, true);
    (g, fight)
}

pub(super) fn info_of(code: &str, params: &str) -> ServerMessage {
    ServerMessage::Info { code: code.to_owned(), params: Some(params.to_owned()) }
}

/// The first walkable cell at exactly `d` from `from`, in cell order.
pub(super) fn cell_at(g: &Grid, from: i32, d: i32) -> i32 {
    (0..510).find(|&c| g.walkable(c, true) && g.distance(c, from) == d).unwrap()
}

/// The healer of the heal tests: monster `MONSTER` with a heal of 10 (2 AP, range 0 to 3), 60 life.
pub(super) fn healing_monster(fight: &mut Fight) -> SpellTable {
    let f = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    f.spells = vec![(9, 1)];
    f.life = 60;
    f.max_life = 60;
    SpellTable::parse("9:1:2:0:3:0:108,10,10,0,100,0d0+0\n").unwrap().with_types("9:3\n").unwrap()
}

/// The members of the range-0 tests: the two monsters are IA 2 with the spell 7 (an attack of range 0).
pub(super) fn range_zero_fight() -> (Grid, Fight, SpellTable) {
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

/// A fight of the two IA 2 monsters with the spell `spell` (level 1, type 0) of the table `text`, the hero on 200.
pub(super) fn spell_fight(spell: u32, text: &str, targets: Option<&str>) -> (Grid, Fight, SpellTable) {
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

/// `get_influence` of the effects of one line of the table (spell 7, level 1).
pub(super) fn influence_of(effects: &str) -> i64 {
    let table = SpellTable::parse(&format!("7:1:3:1:1:0:{effects}\n")).unwrap();
    get_influence(&table.level(7, 1).unwrap().effects)
}

/// Puts a clone of fighter `from` on `cell` with a new id: the fight-level tests need more bodies than the fixture has.
pub(super) fn add_clone(fight: &mut Fight, from: i64, id: i64, cell: i32) {
    let mut f = fight.fighters.iter().find(|f| f.id == from).unwrap().clone();
    f.id = id;
    f.cell = cell;
    fight.fighters.push(f);
}

/// The launch table of the IA 100 monster tests: spell 7, a damage spell of 3 AP at range 1 whose effect has a dice (so its
/// influence is not 0), with `per_target` launches per target.
pub(super) fn ia100_table(per_target: u32) -> SpellTable {
    SpellTable::parse("7:1:3:1:1:0:100,4,4,0,100,1d1+0\n")
        .unwrap()
        .with_types("7:0\n")
        .unwrap()
        .with_targets(&format!("7:1:-:-:0:0:0:{per_target}:0:0\n"))
        .unwrap()
}

/// A started fight where `MONSTER` is a IA 100 monster (IA 100) with spell 7 and `ap` AP, and the other monster is dead, so the
/// IA 100 monster has no friend. The hero stays on its cell 200.
pub(super) fn ia100_fight(per_target: u32, ap: i64) -> (Grid, Fight, SpellTable) {
    let (g, mut fight) = started();
    let table = ia100_table(per_target);
    let ally = MONSTER - 1;
    set_life(&mut fight, ally, 0);
    let m = fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap();
    m.ia = IA_100;
    m.spells = vec![(7, 1)];
    m.max_ap = ap;
    set_mp_ap(&mut fight, MONSTER, 3, ap);
    (g, fight, table)
}

/// Whether `id` carries the invisibility buff (spec 43 R11).
pub(super) fn hidden(fight: &Fight, id: i64) -> bool {
    fight.fighters.iter().any(|f| f.id == id && is_hidden(f))
}

/// The invisibility packet of `actor` on `target` with `turns` (the wire value), whatever its action number.
pub(super) fn invisible(actor: i64, target: i64, turns: i64) -> ServerMessage {
    let (kind, fields) = FightAction::Invisibility { actor, target, turns }.write();
    ServerMessage::GameAction { action: None, kind, fields }
}

/// Whether the message `m` is the invisibility packet of `actor` on `target` with `turns`.
pub(super) fn matches_invisible(m: &ServerMessage, actor: i64, target: i64, turns: i64) -> bool {
    has_invisible(std::slice::from_ref(m), actor, target, turns)
}

/// Whether `out` holds the invisibility packet of `actor` on `target` with `turns`, with or without the cast number.
pub(super) fn has_invisible(out: &[ServerMessage], actor: i64, target: i64, turns: i64) -> bool {
    let want = invisible(actor, target, turns);
    out.iter().any(|m| match (m, &want) {
        (
            ServerMessage::GameAction { kind: k1, fields: f1, .. },
            ServerMessage::GameAction { kind: k2, fields: f2, .. },
        ) => k1 == k2 && f1 == f2,
        _ => false,
    })
}
