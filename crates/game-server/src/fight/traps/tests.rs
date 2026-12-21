//! Tests of the traps and glyphs of the fight (spec 43 R14).

use super::*;
use crate::fight::test_support::*;

const TABLE: &str = "65:1:2:1:5:0:400,70,1\n12:1:2:1:5:0:401,70,1,3,0,0d0+0\n476:1:2:1:5:0:402,70,1,3,0,0d0+0\n\
                     70:1:0:0:0:0:100,10,10\n";
const AREAS: &str = "65:1:Pb:0\n12:1:Pb:0\n476:1:Pb:0\n70:1:Ca:0\n";

fn setup() -> (Grid, Fight, SpellTable, [Starting; 3]) {
    let table = SpellTable::parse(TABLE).unwrap().with_targets(AREAS).unwrap();
    let known = [
        Starting { spell: 65, level: 1, place: 1 },
        Starting { spell: 12, level: 1, place: 2 },
        Starting { spell: 476, level: 1, place: 3 },
    ];
    let (g, fight) = started();
    (g, fight, table, known)
}

fn kinds(out: &[ServerMessage], kind: i32) -> Vec<&Vec<String>> {
    out.iter()
        .filter_map(|m| match m {
            ServerMessage::GameAction { kind: k, fields, .. } if *k == kind => Some(fields),
            _ => None,
        })
        .collect()
}

fn texts(out: &[ServerMessage], kind: i32) -> Vec<String> {
    kinds(out, kind).into_iter().map(|f| f[1..].join(";")).collect()
}

fn far_cell(g: &Grid) -> i32 {
    along(g, 200, 3, 2)
}

#[test]
fn a_trap_is_put_with_the_packets_to_its_team_and_a_second_one_on_the_cell_is_refused() {
    let (g, mut fight, table, known) = setup();
    let cell = far_cell(&g);
    let out = fight.cast(1, &g, 65, cell, &table, &known);
    assert_eq!(fight.traps.len(), 1);
    let t = &fight.traps[0];
    assert_eq!((t.caster, t.cell, t.size, t.color, t.inner.0), (1, cell, 1, 7, 70));
    assert_eq!(texts(&out, 999), vec![format!("GDZ+{cell};1;7"), format!("GDC{cell};Haaaaaaaaz3005;")]);
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().ap = 6;
    let again = fight.cast(1, &g, 65, cell, &table, &known);
    assert_eq!(again, refusal(1, Some(("1229", String::new()))));
    assert_eq!(fight.traps.len(), 1);
}

#[test]
fn a_foe_that_walks_into_the_zone_springs_the_trap_and_takes_the_hit() {
    let (g, mut fight, table, known) = setup();
    let cell = far_cell(&g);
    fight.cast(1, &g, 65, cell, &table, &known);
    set_cell(&mut fight, MONSTER, along(&g, cell, 3, 3));
    let life = life_of(&fight, MONSTER);
    let mut out = Vec::new();
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    assert!(fight.walk_steps(&g, MONSTER, 1, &mut out, vec![along(&g, cell, 3, 2)]));
    assert_eq!(fight.traps.len(), 1, "two cells away, outside the zone of size 1");
    assert!(fight.walk_steps(&g, MONSTER, 2, &mut out, vec![along(&g, cell, 3, 1)]));
    assert!(fight.traps.is_empty(), "the trap sprang and went");
    assert!(life_of(&fight, MONSTER) < life, "the trap spell hit the foe");
    let sprung = texts(&out, 307);
    assert_eq!(sprung, vec![format!("65,{cell},0,1,1,1")]);
    assert!(texts(&out, 999).contains(&format!("GDZ-{cell};1;7")));
}

#[test]
fn the_walk_of_the_character_ends_at_a_stretch_inside_a_trap_zone() {
    let (g, mut fight, table, known) = setup();
    // the trap is cast on a cell next to the first stretch's end; the walk has two stretches
    let first_end = along(&g, 200, 3, 2);
    let cell = along(&g, first_end, 3, 1);
    fight.cast(1, &g, 65, cell, &table, &known);
    set_mp_ap(&mut fight, 1, 6, 6);
    let second_end = along(&g, first_end, 5, 2);
    let path =
        compress(&g, 200, &[along(&g, 200, 3, 1), first_end, along(&g, first_end, 5, 1), second_end], true).unwrap();
    assert!(path.0.len() >= 2, "{path:?}");
    let out = fight.walk(1, &g, &path);
    assert_eq!(fight.cell_of(1), first_end, "{out:?}");
    assert!(fight.traps.is_empty(), "the trap sprang at the end of the walk");
}

/// A trap of size 0: only its own cell is the zone. The inner spell is the hit of the table.
fn size_zero_trap(fight: &mut Fight, table: &SpellTable, cell: i32) {
    fight.zone_levels.insert((70, 1), table.level(70, 1).unwrap().clone());
    fight.traps.push(Trap {
        caster: 1,
        cell,
        size: 0,
        spell: 65,
        inner: (70, table.level(70, 1).unwrap().clone()),
        color: 7,
        revealed_to: None,
    });
}

#[test]
fn the_walk_stops_on_the_first_middle_cell_of_a_stretch_inside_a_trap_zone() {
    let (g, mut fight, table, _known) = setup();
    let stop = along(&g, 200, 3, 2);
    let far = along(&g, 200, 3, 4);
    let path = compress(&g, 200, &[along(&g, 200, 3, 1), stop, along(&g, 200, 3, 3), far], true).unwrap();
    assert_eq!(path.0.len(), 1, "one straight stretch has a middle cell");
    size_zero_trap(&mut fight, &table, stop);
    set_mp_ap(&mut fight, 1, 6, 6);
    let life = life_of(&fight, 1);
    let out = fight.walk(1, &g, &path);
    assert_eq!(fight.cell_of(1), stop, "{out:?}");
    assert_eq!(mp_of(&fight, 1), 4, "two cells walked, the four of the stretch were not");
    assert!(texts(&out, 129).contains(&"1,-2".to_string()));
    assert!(fight.traps.is_empty(), "the trap sprang on the cell where the walk stopped");
    assert!(life_of(&fight, 1) < life);
    let ServerMessage::Movement { path: announced, .. } = &out[0] else { panic!("{out:?}") };
    assert_eq!(announced.destination().map(|c| i32::from(c.0)), Some(stop));
}

#[test]
fn the_walk_still_enters_the_last_cell_of_a_stretch_that_holds_a_trap() {
    let (g, mut fight, table, _known) = setup();
    let far = along(&g, 200, 3, 4);
    let path =
        compress(&g, 200, &[along(&g, 200, 3, 1), along(&g, 200, 3, 2), along(&g, 200, 3, 3), far], true).unwrap();
    assert_eq!(path.0.len(), 1);
    size_zero_trap(&mut fight, &table, far);
    set_mp_ap(&mut fight, 1, 6, 6);
    let out = fight.walk(1, &g, &path);
    assert_eq!(fight.cell_of(1), far, "{out:?}");
    assert_eq!(mp_of(&fight, 1), 2, "the end of the stretch is walked onto");
    assert!(fight.traps.is_empty());
}

#[test]
fn a_glyph_is_put_for_everybody_lasts_its_turns_and_hits_whoever_stands_in_it_at_the_start_of_a_turn() {
    let (g, mut fight, table, known) = setup();
    let cell = far_cell(&g);
    let out = fight.cast(1, &g, 12, cell, &table, &known);
    assert_eq!(texts(&out, 999), vec![format!("GDZ+{cell};1;3"), format!("GDC{cell};Haaaaaaaaa3005;")]);
    assert_eq!((fight.glyphs[0].duration, fight.glyphs[0].color), (3, 3));
    set_cell(&mut fight, MONSTER, along(&g, cell, 3, 1));
    let life = life_of(&fight, MONSTER);
    let out = fight.glyphs_at_turn_start(&g, MONSTER);
    assert_eq!(texts(&out, 307), vec![format!("12,{cell}, 0, 1, 1,1")]);
    assert!(life_of(&fight, MONSTER) < life);
    // the caster's own turns count the glyph down: 3 -> 2 -> 1 -> gone
    set_cell(&mut fight, 1, 200);
    assert!(texts(&fight.glyphs_at_turn_start(&g, 1), 999).is_empty());
    assert!(texts(&fight.glyphs_at_turn_start(&g, 1), 999).is_empty());
    assert_eq!(fight.glyphs[0].duration, 1);
    let gone = fight.glyphs_at_turn_start(&g, 1);
    assert_eq!(texts(&gone, 999), vec![format!("GDZ-{cell};1;3"), format!("GDC{cell}")]);
    assert!(fight.glyphs.is_empty());
}

#[test]
fn the_glyph_of_the_spell_476_springs_at_the_end_of_the_turn_only_and_on_a_walkable_cell() {
    let (g, mut fight, table, known) = setup();
    let cell = far_cell(&g);
    fight.cast(1, &g, 476, cell, &table, &known);
    assert_eq!((fight.glyphs.len(), fight.glyphs[0].color), (1, 0));
    set_cell(&mut fight, MONSTER, cell);
    let life = life_of(&fight, MONSTER);
    assert!(fight.glyphs_at_turn_start(&g, MONSTER).is_empty());
    assert_eq!(life_of(&fight, MONSTER), life);
    let end = fight.glyphs_at_turn_end(&g, MONSTER);
    assert_eq!(texts(&end, 307).len(), 1);
    assert!(life_of(&fight, MONSTER) < life);
}

#[test]
fn a_glyph_does_not_spring_on_its_caster_when_its_spell_spares_the_caster() {
    let (g, mut fight, table, known) = setup();
    let cell = far_cell(&g);
    fight.cast(1, &g, 12, cell, &table, &known);
    fight.glyphs[0].placer_targets = vec![2];
    set_cell(&mut fight, 1, cell);
    let life = life_of(&fight, 1);
    assert!(texts(&fight.glyphs_at_turn_start(&g, 1), 307).is_empty());
    assert_eq!(life_of(&fight, 1), life);
}

#[test]
fn the_zones_of_a_dead_caster_go_with_their_packets() {
    let (g, mut fight, table, known) = setup();
    let cell = far_cell(&g);
    fight.cast(1, &g, 65, cell, &table, &known);
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().ap = 6;
    let other = along(&g, cell, 5, 1);
    fight.cast(1, &g, 12, other, &table, &known);
    set_life(&mut fight, 1, 0);
    let out = fight.drop_zones_of_dead();
    assert!(fight.traps.is_empty() && fight.glyphs.is_empty());
    let t = texts(&out, 999);
    assert!(t.contains(&format!("GDZ-{cell};1;7")) && t.contains(&format!("GDZ-{other};1;3")), "{t:?}");
}

#[test]
fn the_perception_keeps_the_team_that_revealed_the_traps_and_shows_them() {
    let (g, mut fight, table, known) = setup();
    let cell = far_cell(&g);
    fight.cast(1, &g, 65, cell, &table, &known);
    let out = fight.reveal_traps(0);
    assert_eq!(fight.traps[0].revealed_to, Some(0));
    assert_eq!(texts(&out, 999), vec![format!("GDZ+{cell};1;7"), format!("GDC{cell};Haaaaaaaaz3005;")]);
}

#[test]
fn the_colours_follow_the_tables() {
    assert_eq!([65, 69, 71, 73, 77, 79, 80, 999].map(trap_color), [7, 10, 9, 12, 11, 8, 13, 7]);
    assert_eq!([10, 12, 13, 15, 17, 476, 1072, 999].map(glyph_color), [4, 3, 6, 5, 2, 0, 0, 4]);
}

#[test]
fn a_carried_fighter_set_down_by_a_push_springs_the_trap_on_the_cell_it_falls_on() {
    // spec 43 R12, spec 47 §27: a push (and a pull, the same path) sets the carried one down, then the traps there spring
    let table = SpellTable::parse(&format!("{TABLE}7:1:2:1:1:0:5,1,1\n")).unwrap().with_targets(AREAS).unwrap();
    let known = [Starting { spell: 65, level: 1, place: 1 }, Starting { spell: 7, level: 1, place: 2 }];
    let (g, mut fight) = started();
    let cell = along(&g, 200, 3, 1);
    set_cell(&mut fight, MONSTER, cell);
    set_cell(&mut fight, MONSTER - 1, cell);
    link_carry(&mut fight, MONSTER, MONSTER - 1);
    fight.zone_levels.insert((70, 1), table.level(70, 1).unwrap().clone());
    fight.traps.push(Trap {
        caster: 1,
        cell,
        size: 0,
        spell: 65,
        inner: (70, table.level(70, 1).unwrap().clone()),
        color: 7,
        revealed_to: None,
    });
    let life = life_of(&fight, MONSTER - 1);
    let carrier_life = life_of(&fight, MONSTER);
    let out = fight.cast(1, &g, 7, cell, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), along(&g, 200, 3, 2), "the carrier left the cell");
    assert_eq!(fight.cell_of(MONSTER - 1), cell, "the carried one fell where the carrier stood");
    assert!(fight.traps.is_empty(), "{out:?}");
    assert!(life_of(&fight, MONSTER - 1) < life, "the trap hit the one who fell");
    assert_eq!(life_of(&fight, MONSTER), carrier_life, "the carrier had already left the cell");
    let throw_at = out.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: 51, .. })).unwrap();
    let spring_at = out.iter().position(|m| matches!(m, ServerMessage::GameAction { kind: 307, .. })).unwrap();
    assert!(throw_at < spring_at, "the trap springs after the fall");
}

#[test]
fn a_push_that_ends_in_the_zone_of_a_trap_springs_it() {
    let table = SpellTable::parse(&format!("{TABLE}3:1:2:1:5:0:5,3,3\n"))
        .unwrap()
        .with_targets(&format!("{AREAS}3:1:Pa:0\n"))
        .unwrap();
    let known = [Starting { spell: 65, level: 1, place: 1 }, Starting { spell: 3, level: 1, place: 2 }];
    let (g, mut fight) = started();
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().ap = 12;
    let victim = along(&g, 200, 3, 1);
    set_cell(&mut fight, MONSTER, victim);
    // a trap four cells out: the push of three cells ends one cell from it
    fight.zone_levels.insert((70, 1), table.level(70, 1).unwrap().clone());
    fight.traps.push(Trap {
        caster: 1,
        cell: along(&g, 200, 3, 5),
        size: 1,
        spell: 65,
        inner: (70, table.level(70, 1).unwrap().clone()),
        color: 7,
        revealed_to: None,
    });
    let life = life_of(&fight, MONSTER);
    let out = fight.cast(1, &g, 3, victim, &table, &known);
    assert_eq!(fight.cell_of(MONSTER), along(&g, 200, 3, 4), "{out:?}");
    assert!(fight.traps.is_empty(), "{out:?}");
    assert!(life_of(&fight, MONSTER) < life);
}

#[test]
fn the_packets_of_a_trap_go_to_its_own_team_and_to_the_team_that_revealed_it() {
    assert!(Trap::visible_to(0, 0, None) && !Trap::visible_to(1, 0, None));
    assert!(Trap::visible_to(1, 1, None) && !Trap::visible_to(0, 1, None));
    assert!(Trap::visible_to(0, 1, Some(0)), "a trap of the monsters shown by the perception of the characters");
    assert!(Trap::visible_to(1, 1, Some(0)), "the own team keeps seeing it after the reveal");
    let (g, mut fight, table, _known) = setup();
    let cell = far_cell(&g);
    // a trap of the monsters is not announced to the characters, and goes away without a packet to them
    set_mp_ap(&mut fight, MONSTER, 3, 6);
    fight.zone_levels.insert((70, 1), table.level(70, 1).unwrap().clone());
    fight.traps.push(Trap {
        caster: MONSTER,
        cell,
        size: 1,
        spell: 65,
        inner: (70, table.level(70, 1).unwrap().clone()),
        color: 7,
        revealed_to: None,
    });
    let mut out = Vec::new();
    set_cell(&mut fight, 1, along(&g, cell, 3, 3));
    assert!(fight.traps_visible_to_heroes().is_empty());
    out.extend(fight.reveal_traps(0));
    assert_eq!(texts(&out, 999), vec![format!("GDZ+{cell};1;7"), format!("GDC{cell};Haaaaaaaaz3005;")]);
    assert_eq!(fight.traps_visible_to_heroes().len(), 1);
}

#[test]
fn the_walk_of_a_monster_ends_at_a_stretch_inside_a_trap_zone() {
    let (g, mut fight, table, known) = setup();
    let first_end = along(&g, 200, 3, 2);
    let cell = along(&g, first_end, 3, 1);
    fight.cast(1, &g, 65, cell, &table, &known);
    let start = along(&g, 200, 3, 0);
    set_cell(&mut fight, MONSTER, start);
    set_mp_ap(&mut fight, MONSTER, 8, 6);
    let second_end = along(&g, first_end, 5, 2);
    let steps = vec![along(&g, start, 3, 1), first_end, along(&g, first_end, 5, 1), second_end];
    let mut out = Vec::new();
    assert!(fight.walk_steps(&g, MONSTER, 1, &mut out, steps));
    assert_eq!(fight.cell_of(MONSTER), first_end, "{out:?}");
    assert!(fight.traps.is_empty(), "the trap sprang at the end of the cut walk");
}

#[test]
fn the_walk_of_a_monster_stops_on_the_first_middle_cell_of_a_stretch_inside_a_trap_zone() {
    let (g, mut fight, table, _known) = setup();
    let start = along(&g, 200, 3, 0);
    let stop = along(&g, start, 3, 2);
    let far = along(&g, start, 3, 4);
    set_cell(&mut fight, MONSTER, start);
    set_mp_ap(&mut fight, MONSTER, 6, 6);
    size_zero_trap(&mut fight, &table, stop);
    let life = life_of(&fight, MONSTER);
    let steps = vec![along(&g, start, 3, 1), stop, along(&g, start, 3, 3), far];
    let mut out = Vec::new();
    assert!(fight.walk_steps(&g, MONSTER, 1, &mut out, steps));
    assert_eq!(fight.cell_of(MONSTER), stop, "{out:?}");
    assert_eq!(mp_of(&fight, MONSTER), 4);
    assert!(texts(&out, 129).contains(&format!("{MONSTER},-2")));
    assert!(fight.traps.is_empty());
    assert!(life_of(&fight, MONSTER) < life);
}

#[test]
fn a_push_ends_on_the_first_cell_of_a_trap_zone() {
    let table = SpellTable::parse(&format!("{TABLE}3:1:2:1:5:0:5,3,3\n"))
        .unwrap()
        .with_targets(&format!("{AREAS}3:1:Pa:0\n"))
        .unwrap();
    let _known = [Starting { spell: 65, level: 1, place: 1 }, Starting { spell: 3, level: 1, place: 2 }];
    let (g, mut fight) = started();
    fight.fighters.iter_mut().find(|f| f.id == 1).unwrap().ap = 12;
    let victim = along(&g, 200, 3, 1);
    set_cell(&mut fight, MONSTER, victim);
    // a trap of size 2 five cells out: the zone starts at the third cell of the push, which would reach the fifth
    fight.zone_levels.insert((70, 1), table.level(70, 1).unwrap().clone());
    fight.traps.push(Trap {
        caster: 1,
        cell: along(&g, 200, 3, 6),
        size: 2,
        spell: 65,
        inner: (70, table.level(70, 1).unwrap().clone()),
        color: 7,
        revealed_to: None,
    });
    assert_eq!(
        fight.slide_blocked(&g, victim, 3, 5).0,
        along(&g, 200, 3, 4),
        "the zone starts four cells from the origin"
    );
    // the same push without the trap goes the whole way
    fight.traps.clear();
    assert_eq!(fight.slide_blocked(&g, victim, 3, 5).0, along(&g, 200, 3, 6));
}

fn odd_even_setup() -> (Grid, Fight, SpellTable, [Starting; 2]) {
    let table = SpellTable::parse("1072:1:2:1:5:0:1000,1077,1\n1073:1:2:1:5:0:1001,1077,1\n")
        .unwrap()
        .with_targets("1072:1:Pb:0\n1073:1:Pb:0\n")
        .unwrap();
    let known = [Starting { spell: 1072, level: 1, place: 1 }, Starting { spell: 1073, level: 1, place: 2 }];
    let (g, fight) = started();
    (g, fight, table, known)
}

#[test]
fn the_even_and_odd_glyphs_cover_two_groups_of_cells_of_size_0_and_one_turn() {
    let (g, mut fight, table, known) = odd_even_setup();
    let out = fight.cast(1, &g, 1072, far_cell(&g), &table, &known);
    let even: Vec<i32> = fight.glyphs.iter().map(|g| g.cell).collect();
    // the last cell of each short row is on the skipped list, which stops at 463: the cell 492 is not on it
    let want: Vec<i32> = (0..510).filter(|c| c % 29 <= 13 || *c == 492).collect();
    assert_eq!(even, want, "the cells 0 to 13 of each 29, never the last of a short row");
    assert!(fight.glyphs.iter().all(|g| g.size == 0 && g.duration == 1 && g.color == 0 && g.spell == 1072));
    assert!(texts(&out, 999).contains(&"GDZ+0;0;0".to_owned()), "{:?}", texts(&out, 999).len());
    assert!(texts(&out, 999).contains(&"GDC0;Haaaaaaaaa3005;".to_owned()));

    let (g, mut fight, table, known) = odd_even_setup();
    fight.cast(1, &g, 1073, far_cell(&g), &table, &known);
    let odd: Vec<i32> = fight.glyphs.iter().map(|g| g.cell).collect();
    assert_eq!(odd, (0..510).filter(|c| (14..=27).contains(&(c % 29))).collect::<Vec<i32>>());
    assert!(even.iter().all(|c| !odd.contains(c)), "the two groups do not meet");
}

#[test]
fn a_fighter_on_an_even_or_odd_glyph_dies_at_the_start_of_its_turn_without_a_spring_packet() {
    let (g, mut fight, table, known) = odd_even_setup();
    fight.cast(1, &g, 1072, far_cell(&g), &table, &known);
    set_cell(&mut fight, MONSTER, 29 * 3 + 5);
    let out = fight.glyphs_at_turn_start(&g, MONSTER);
    assert_eq!(life_of(&fight, MONSTER), 0, "{out:?}");
    assert!(texts(&out, 307).is_empty());
    // outside the group nothing happens
    let (g, mut fight, table, known) = odd_even_setup();
    fight.cast(1, &g, 1072, far_cell(&g), &table, &known);
    set_cell(&mut fight, MONSTER, 29 * 3 + 20);
    fight.glyphs_at_turn_start(&g, MONSTER);
    assert!(life_of(&fight, MONSTER) > 0);
}

#[test]
fn the_monster_1045_loses_resistances_on_the_even_and_odd_glyphs_instead_of_dying() {
    let (g, mut fight, table, known) = odd_even_setup();
    fight.fighters.iter_mut().find(|f| f.id == MONSTER).unwrap().template = Some(1045);
    fight.cast(1, &g, 1073, far_cell(&g), &table, &known);
    set_cell(&mut fight, MONSTER, 29 * 3 + 20);
    let out = fight.glyphs_at_turn_start(&g, MONSTER);
    assert!(life_of(&fight, MONSTER) > 0, "{out:?}");
    let buffs: Vec<(u32, i64, i32)> = fight
        .fighters
        .iter()
        .find(|f| f.id == MONSTER)
        .unwrap()
        .buffs
        .iter()
        .map(|b| (b.effect, b.value, b.turns))
        .collect();
    assert_eq!(buffs, vec![(215, 400, 3), (216, 400, 3)], "two turns, one more for a buff put on oneself");
    assert_eq!(out.iter().filter(|m| matches!(m, ServerMessage::FightBuff(_))).count(), 2);
    assert_eq!(texts(&out, 1077), vec![format!("{MONSTER},,1")]);
    let shown: Vec<i32> = out
        .iter()
        .filter_map(|m| match m {
            ServerMessage::GameAction { kind, fields, .. } if fields[0] == "-100" => Some(*kind),
            _ => None,
        })
        .collect();
    assert_eq!(shown, vec![216, 215]);
}

#[test]
fn the_ia20_glyph_teleports_the_caster_springs_a_trap_and_lasts_100_turns() {
    let (g, mut fight, table, known) = setup();
    let cell = far_cell(&g);
    fight.cast(1, &g, 65, cell, &table, &known);
    assert_eq!(fight.traps.len(), 1);
    let life = life_of(&fight, 1);
    let out = fight.place_ia20(&g, 1, cell, 949, 1);
    assert_eq!(fight.cell_of(1), cell);
    assert!(fight.traps.is_empty(), "the trap on the landing cell sprang");
    assert!(life_of(&fight, 1) < life);
    assert_eq!(fight.glyphs.len(), 1);
    assert_eq!(
        (fight.glyphs[0].size, fight.glyphs[0].duration, fight.glyphs[0].color, fight.glyphs[0].cell),
        (0, 100, 0, cell)
    );
    assert!(texts(&out, 4).iter().any(|t| t.contains(&format!("1,{cell}"))));
    assert!(texts(&out, 999).contains(&format!("GDZ+{cell};0;0")));
    assert!(texts(&out, 999).contains(&format!("GDC{cell};Haaaaaaaaa3005;")));

    // a held cell does not move the caster; the glyph is still put
    let (g, mut fight, _, _) = setup();
    let cell = far_cell(&g);
    set_cell(&mut fight, MONSTER, cell);
    let out = fight.place_ia20(&g, 1, cell, 949, 1);
    assert_eq!(fight.cell_of(1), 200);
    assert!(texts(&out, 4).is_empty());
    assert_eq!((fight.glyphs.len(), fight.glyphs[0].size, fight.glyphs[0].duration), (1, 0, 100));

    // a cell that is not walkable does nothing
    let (mut g, mut fight, _, _) = setup();
    let cell = far_cell(&g);
    g.cells[cell as usize].movement = 0;
    let out = fight.place_ia20(&g, 1, cell, 949, 1);
    assert!(out.is_empty());
    assert!(fight.glyphs.is_empty());
    assert_eq!(fight.cell_of(1), 200);
}
