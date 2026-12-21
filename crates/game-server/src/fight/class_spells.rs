//! Every spell of the twelve classes cast in a fight with the spell tables of the pack (`DOFUS_RETRO_DADOS`): for each
//! class, the spells it knows at level 200, at their highest grade, by a character with AP and MP to spare against
//! two monsters with a lot of life. A spell is played when one of its natural targets (a monster, the caster, a free
//! cell at its range) takes it, in the states the spell needs, and the cast does something (a fighter changes, or the
//! fight tells of an effect beyond the cast: a glyph, a trap, a summon); the test lists the spells that no target takes,
//! those taken without any effect, and the ones that bring the fight down.
//! Without the pack the test does nothing.

use super::test_support::*;
use crate::fight::*;
use crate::spells::{self, Starting};
use std::collections::HashSet;

/// The monsters of the test fight and their life (enough for every spell of a class).
const FOES: [i64; 2] = [-1, -2];
const FOE_LIFE: i64 = 1_000_000;
/// A summon of the caster and an ally of it, both at half life (the heals have something to heal).
const SUMMON: i64 = -50;
const ALLY: i64 = -51;
/// The effect that throws the fighter the caster carries.
const THROW: u32 = 51;
/// AP and MP given to the caster before each spell (more than any spell costs).
const PLENTY: (i64, i64) = (99, 99);

fn accepted(out: &[ServerMessage]) -> bool {
    out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind: 300 | 302 | 303 | 305, .. }))
}

/// The actions of a cast that only tell of the cast itself: the cast, its critical hit or failure, the AP and MP spent.
const CAST_ONLY: [i32; 7] = [300, 301, 302, 303, 305, 102, 129];

/// What the fight looks like apart from the AP and MP of the caster and its list of casts: a cast that leaves it as it
/// was and tells of nothing else had no effect.
fn print(fight: &Fight) -> String {
    let mut v = Vec::new();
    for f in &fight.fighters {
        let (ap, mp) = if f.id == 1 { (0, 0) } else { (f.ap, f.mp) };
        v.push(format!(
            "{} {} {}/{} {}/{} {}/{} {} {:?} {:?} {:?} {:?} {:?} {:?}",
            f.id,
            f.team,
            f.life,
            f.max_life,
            ap,
            f.max_ap,
            mp,
            f.max_mp,
            f.cell,
            f.stats,
            f.buffs,
            f.states,
            f.summoner,
            f.carrying,
            f.carried_by
        ));
    }
    v.join("\n")
}

/// The cast changed the fight or told of an effect beyond the cast.
fn took_effect(before: &str, fight: &Fight, out: &[ServerMessage]) -> bool {
    before != print(fight)
        || out.iter().any(|m| matches!(m, ServerMessage::GameAction { kind, .. } if !CAST_ONLY.contains(kind)))
}

/// The cells worth trying for `spell` of `level`: each monster, the caster, then free cells from the nearest to the
/// farthest of its range (the summons and the traps want an empty cell).
fn targets(g: &Grid, fight: &Fight, level: &spells::SpellLevel) -> Vec<i32> {
    let me = fight.fighters.iter().find(|f| f.id == 1).map_or(0, |f| f.cell);
    let taken: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).collect();
    let mut v: Vec<i32> = fight.fighters.iter().filter(|f| f.team != 0).map(|f| f.cell).collect();
    v.push(me);
    v.extend(fight.fighters.iter().filter(|f| f.team == 0 && f.id != 1).map(|f| f.cell));
    let (lo, hi) = (level.min_range.max(0), level.max_range.max(level.min_range).max(1));
    for d in lo..=hi.min(8) {
        let mut free: Vec<i32> = (0..g.count() as i32)
            .filter(|&c| g.walkable(c, true) && !taken.contains(&c) && g.distance(c, me) == d)
            .collect();
        free.truncate(6);
        v.extend(free);
    }
    v
}

#[test]
fn every_spell_of_every_class_is_played_in_a_fight_and_takes_effect() {
    let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS").map(std::path::PathBuf::from) else { return };
    let Ok(all) = spells::load(Some(&pack.join("servidor"))) else { return };
    // the creatures the classes summon, from the monster table of the pack, as a real fight gets them
    let Ok(monsters) = crate::monsters::Table::load(Some(&pack.join("servidor"))) else { return };
    let summons = monsters.sheets.clone();
    let mut never = Vec::new();
    let mut empty = Vec::new();
    let mut tried = 0;
    for breed in 1..=12u16 {
        let known: Vec<Starting> = all
            .classes
            .at_level(breed, 200)
            .into_iter()
            .map(|s| {
                let top = (1..=6u8).rev().find(|l| all.table.level(s.spell, *l).is_some()).unwrap_or(1);
                Starting { level: top, ..s }
            })
            .collect();
        for k in &known {
            let Some(level) = all.table.level(k.spell, k.level) else { continue };
            tried += 1;
            let tries = targets(&grid(), &started().1, level).len() + 2;
            let played =
                [false, true].into_iter().flat_map(|extras| (0..tries).map(move |i| (extras, i))).any(|(extras, i)| {
                    let (mut g, fight) = started();
                    let mut fight = fight.with_summon_sheets(summons.clone());
                    for c in &mut g.cells {
                        c.free_sight = true;
                    }
                    for f in fight.fighters.iter_mut().filter(|f| FOES.contains(&f.id) || f.team != 0) {
                        f.life = FOE_LIFE;
                        f.max_life = FOE_LIFE;
                    }
                    set_mp_ap(&mut fight, 1, PLENTY.1, PLENTY.0);
                    // a spell that needs a state (the Pandawa's drunk ones) is cast in it; how the class gets the state
                    // is checked apart
                    if let Some(f) = fight.fighters.iter_mut().find(|f| f.id == 1) {
                        for st in &level.needed_states {
                            f.states.insert(*st, 1);
                        }
                    }
                    // a monster stands at the reach of the spell, so that the spells that hit have someone to hit
                    let me = fight.fighters.iter().find(|f| f.id == 1).map_or(0, |f| f.cell);
                    let taken: HashSet<i32> = fight.fighters.iter().map(|f| f.cell).collect();
                    let reach = level.min_range.max(1).min(level.max_range.max(1));
                    if let Some(c) = (0..g.count() as i32)
                        .find(|&c| g.walkable(c, true) && !taken.contains(&c) && g.distance(c, me) == reach)
                    {
                        if let Some(f) = fight.fighters.iter_mut().find(|f| f.team != 0) {
                            f.cell = c;
                        }
                    }
                    // a summon of the caster and an ally stand next to it (some spells only touch a summon, or an ally)
                    let around: Vec<i32> = (0..g.count() as i32)
                        .filter(|&c| {
                            g.walkable(c, true) && g.distance(c, me) == 1 && !fight.fighters.iter().any(|f| f.cell == c)
                        })
                        .take(2)
                        .collect();
                    if let (true, Some(model), [summon, ally]) =
                        (extras, fight.fighters.iter().find(|f| f.team != 0).cloned(), around.as_slice())
                    {
                        for (id, cell, summoner) in [(SUMMON, *summon, Some(1)), (ALLY, *ally, None)] {
                            let mut f = model.clone();
                            (f.id, f.team, f.cell, f.summoner) = (id, 0, cell, summoner);
                            (f.life, f.max_life) = (FOE_LIFE / 2, FOE_LIFE);
                            fight.fighters.push(f);
                        }
                    }
                    // a throwing spell (effect 51) needs someone carried: the caster carries the ally
                    if extras && level.effects.iter().any(|e| e.id == THROW) {
                        let me_cell = fight.fighters.iter().find(|f| f.id == 1).map_or(0, |f| f.cell);
                        for f in fight.fighters.iter_mut() {
                            if f.id == 1 {
                                f.carrying = Some(ALLY);
                            } else if f.id == ALLY {
                                (f.carried_by, f.cell) = (Some(1), me_cell);
                            }
                        }
                    }
                    let Some(&cell) = targets(&g, &fight, level).get(i) else { return false };
                    let before = print(&fight);
                    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        fight.cast(1, &g, k.spell, cell, &all.table, &known)
                    }));
                    match out {
                        Ok(out) if accepted(&out) && !took_effect(&before, &fight, &out) => {
                            empty.push((breed, k.spell, k.level, cell));
                            false
                        }
                        Ok(out) => accepted(&out),
                        Err(_) => {
                            never.push(format!(
                                "classe {breed}, feitiço {} grau {}: o servidor caiu (casa {cell})",
                                k.spell, k.level
                            ));
                            true
                        }
                    }
                });
            let hollow: Vec<i32> = empty.iter().filter(|e| e.0 == breed && e.1 == k.spell).map(|e| e.3).collect();
            if !played && !hollow.is_empty() {
                never.push(format!(
                    "classe {breed}, feitiço {} grau {}: aceito sem efeito nenhum (casas {hollow:?})",
                    k.spell, k.level
                ));
            } else if !played {
                never.push(format!(
                    "classe {breed}, feitiço {} grau {}: nenhum alvo aceito (alcance {}-{}, PA {})",
                    k.spell, k.level, level.min_range, level.max_range, level.ap
                ));
            }
        }
    }
    assert!(tried > 200, "only {tried} spells tried");
    assert!(never.is_empty(), "{} of {tried}:\n{}", never.len(), never.join("\n"));
}

#[test]
fn the_pandawa_gets_drunk_with_its_own_spell() {
    let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS").map(std::path::PathBuf::from) else { return };
    let Ok(all) = spells::load(Some(&pack.join("servidor"))) else { return };
    // Picole (686), the spell that makes the Pandawa drunk: state 1, which its drunk spells need
    const DRINK: u32 = 686;
    const DRUNK: i64 = 1;
    let known = [Starting { spell: DRINK, level: 6, place: 1 }];
    let (g, mut fight) = started();
    set_mp_ap(&mut fight, 1, PLENTY.1, PLENTY.0);
    let me = fight.fighters.iter().find(|f| f.id == 1).unwrap().cell;
    assert!(accepted(&fight.cast(1, &g, DRINK, me, &all.table, &known)));
    assert!(fight.fighter_has_state(1, DRUNK));
}
