//! A whole fight without a window (C19), against the fake server and the synthetic pack: walk next to the monster
//! group, place, get ready, see the reachable cells, walk, pick a spell in the bar, see the range, cast until the
//! monster falls, and come back to the map. The fake fight rules are made up (see `fake_server`). The game bar is the
//! synthetic pack template (`UI_Banner`): the spell is picked in its slot and "ready" is its end-turn button; each
//! cast plays the spell effect sheet the fake server names.

use client::app::{App, SilentPlayer};
use headless_client::fake_server::{FakeServer, WorldConfig, MONSTER_FIGHTER};
use retro_game::fight::FightPhase;
use retro_game::logical::CellRole;
use retro_game::resources::Resources;
use retro_game::synthetic;
use retro_game::synthetic_ui;
use retro_game::ui::{Event, Role, Screen, HEIGHT};
use std::time::{Duration, Instant};

fn until(app: &mut App, clock: &mut u64, what: &str, cond: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !cond(app) {
        assert!(
            Instant::now() < end,
            "waiting for {what}; screen {:?}, notice {:?}, infos {:?}",
            app.ui.screen,
            app.ui.notice,
            app.game.infos.last()
        );
        *clock += 16;
        app.step(*clock);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn click_cell(app: &mut App, c: i32) {
    let (x, y) = app.game.map.as_ref().unwrap().grid.center(c);
    app.event(Event::Click { x, y: y + 2.0 });
}

#[test]
fn fight_against_the_group() {
    let pack = std::env::temp_dir().join(format!("client-fight-{}", std::process::id()));
    synthetic::write_pack(&pack).unwrap();
    let cfg = WorldConfig { existing: vec![("Quadrado".into(), 1)], stroll: None, ..Default::default() };
    let srv = FakeServer::start(cfg).unwrap();
    let rec = Resources::open(&pack, "pt").unwrap();
    let mut app = App::new(Some(rec), format!("127.0.0.1:{}", srv.login_port), Box::new(SilentPlayer::default()));
    app.ui.account = "conta".into();
    app.ui.password = "segredo".into();
    let mut t = 0u64;
    app.event(Event::Confirm);
    until(&mut app, &mut t, "servers", |a| a.ui.screen == Screen::Servers);
    app.event(Event::Confirm);
    until(&mut app, &mut t, "characters", |a| a.ui.screen == Screen::Characters);
    app.event(Event::Confirm);
    until(&mut app, &mut t, "map 1001", |a| a.game.map.is_some() && a.game.own_actor().is_some());

    // to map 1002 through the east exit, where the group stands
    let east = *synthetic::maps()[0].exits.keys().max().unwrap();
    click_cell(&mut app, east);
    until(&mut app, &mut t, "map 1002", |a| {
        a.game.map.as_ref().is_some_and(|m| m.id == 1002)
            && a.game.own_actor().is_some()
            && a.game.actors.contains_key(&-2)
    });
    // next to the group: the fight starts
    let group = app.game.actors[&-2].cell;
    let grid = app.game.map.as_ref().unwrap().grid.clone();
    let next = [1u8, 3, 5, 7]
        .iter()
        .map(|&d| grid.neighbor(group, d, false))
        .find(|&c| c >= 0 && grid.walkable(c, false))
        .unwrap();
    click_cell(&mut app, next);
    until(&mut app, &mut t, "placement", |a| {
        a.game.fight.as_ref().is_some_and(|f| f.phase == FightPhase::Placement && f.fighters.len() == 2)
    });
    {
        let f = app.game.fight.as_ref().unwrap();
        assert_eq!(f.places[0].len(), 3);
        assert_eq!(
            app.game.logical_scene().cells_with(CellRole::PlacementMine),
            f.places[0],
            "my placement cells are shown"
        );
    }
    // place on another cell of my team, then get ready
    let other = app.game.fight.as_ref().unwrap().places[0][1];
    click_cell(&mut app, other);
    until(&mut app, &mut t, "placed", |a| a.game.fight.as_ref().unwrap().my_fighter().is_some_and(|f| f.cell == other));
    let frame = app.frame().clone();
    assert_eq!((frame.width, frame.height), (742, HEIGHT));
    // the end-turn button of the pack bar shows in a fight; clicking it in the placement means "ready"
    let ready = app.ui.layout(Screen::Game).widget(Role::EndTurn).expect("end-turn button in the bar template");
    let at = |img: &retro_data::png::Image, x: f32, y: f32| img.point(x as u32, y as u32);
    assert_eq!(at(&frame, ready.x + ready.w / 2.0, ready.y + 4.0), Some(synthetic_ui::NEXT_TURN_BUTTON));
    app.event(Event::Click { x: ready.x + 5.0, y: ready.y + 5.0 });
    until(&mut app, &mut t, "my turn", |a| a.game.fight.as_ref().unwrap().my_turn());
    {
        let f = app.game.fight.as_ref().unwrap();
        let me = f.my_fighter().unwrap();
        assert_eq!((me.ap, me.mp), (6, 3));
        let reach = f.reachable(&grid);
        assert!(!reach.is_empty() && reach.iter().all(|&c| grid.distance(me.cell, c) <= 3));
        assert_eq!(app.game.logical_scene().cells_with(CellRole::Reachable), reach, "reachable cells shown in my turn");
    }

    // pick spell 1 in the bar (slot 1 of the pack template)
    let slot = app.ui.layout(Screen::Game).widget(Role::Shortcut(1)).expect("spell slot 1 in the bar template");
    let pick = move |app: &mut App| app.event(Event::Click { x: slot.x + 5.0, y: slot.y + 5.0 });
    let mut effect_seen = false;
    let mut casts = 0;
    for round in 0..8 {
        let Some(f) = app.game.fight.as_ref() else { break };
        if f.phase != FightPhase::Running {
            break;
        }
        let me = f.my_fighter().unwrap().clone();
        let target = f.fighters[&MONSTER_FIGHTER].cell;
        let level = app.game.spell_levels[&1].clone();
        if me.ap >= 3 && f.check_cast(&grid, &level, target).is_ok() {
            pick(&mut app);
            assert_eq!(app.game.fight.as_ref().unwrap().selected_spell, Some(1), "round {round}");
            assert!(app.game.logical_scene().cells_with(CellRole::Range).contains(&target), "range shown");
            click_cell(&mut app, target);
            casts += 1;
            let before = app.game.fight.as_ref().unwrap().fighters[&MONSTER_FIGHTER].life;
            until(&mut app, &mut t, "hit", |a| {
                a.game
                    .fight
                    .as_ref()
                    .is_none_or(|f| f.phase == FightPhase::Ended || f.fighters[&MONSTER_FIGHTER].life < before)
            });
            // the cast plays the spell effect on the target cell
            if !app.game.effects.is_empty() {
                let img = app.frame().clone();
                effect_seen |= img.rgba.chunks(4).any(|p| p == synthetic_ui::EFFECT);
            }
        } else if me.mp > 0 && me.ap >= 3 {
            // walk one cell closer
            let reach = f.reachable(&grid);
            let best = *reach.iter().min_by_key(|&&c| grid.distance(c, target)).unwrap();
            click_cell(&mut app, best);
            until(&mut app, &mut t, "walked", |a| {
                a.game.fight.as_ref().unwrap().my_fighter().is_some_and(|f| f.cell == best)
                    && a.game.own_actor().is_some_and(|x| x.movement.is_none())
            });
        } else {
            app.event(Event::Confirm);
            until(&mut app, &mut t, "turn back", |a| a.game.fight.as_ref().is_some_and(|f| f.my_turn()));
        }
    }
    assert_eq!(casts, 2, "20 life, 10 per cast");
    assert!(effect_seen, "the spell effect was drawn");
    until(&mut app, &mut t, "back on the map", |a| a.game.fight.is_none() && a.game.own_actor().is_some());
    assert_eq!(app.game.map.as_ref().unwrap().id, 1002);
    let _ = std::fs::remove_dir_all(&pack);
}
