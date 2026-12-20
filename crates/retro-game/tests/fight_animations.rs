//! The figures of a fight play their cast and their hit once, with the sounds of the sheet, and then stand again.

use retro_game::actors::MapActor;
use retro_game::animation::Trigger;
use retro_game::grid::Grid;
use retro_game::resources::Resources;
use retro_game::synthetic::{self, AnimationBuilder};
use retro_protocol::ids::{CellId, Color, SpriteId};
use retro_protocol::map::Actor;
use serde_json::json;

fn frames(n: usize) -> Vec<synthetic::Screen> {
    (0..n).map(|i| synthetic::avatar_frame("S", i, false, false)).collect()
}

#[test]
fn a_cast_plays_once_with_its_sound_and_the_figure_stands_again() {
    let root = std::env::temp_dir().join(format!("retro-fight-anim-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    synthetic::write_pack(&root).unwrap();
    // a figure with a standing pose and a cast whose frame 1 carries a sound
    let sound = json!([{"quadro": 1, "tipo": "som", "nome": "cast", "som": "efeito_sonoro/1"}]);
    synthetic::write_sheet(
        &root.join("figuras/10"),
        "figure",
        12.0,
        true,
        &[
            AnimationBuilder::new("staticS", (20.0, 60.0), frames(2)),
            AnimationBuilder::new("anim1S", (20.0, 60.0), frames(4)).with("eventos", sound),
        ],
    )
    .unwrap();
    let mut rec = Resources::open(&root, "pt").unwrap();
    let m = synthetic::maps().remove(1);
    let grid = Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    let line = Actor::character(1, "A", 1, 0, CellId(m.input as u16), 2, SpriteId(10), [Color::NONE; 3], &[]);
    let mut a = MapActor::from_protocol(&line, 0).unwrap();
    a.play("anim1", None, 1000);
    assert_eq!(a.action, "anim1");
    let mut events = Vec::new();
    // 12 frames a second: the sound frame is reached at 83 ms, the four frames are over at 333 ms
    for t in (1000..1600).step_by(20) {
        events.extend(a.advance(&grid, &mut rec, t).0);
    }
    assert_eq!(events.iter().filter(|e| matches!(e, Trigger::Sound { .. })).count(), 1, "{events:?}");
    assert_eq!(a.action, "static", "the cast is over and the figure stands again");
    // a figure that has no such animation does not stay stuck in it
    a.play("anim9", None, 2000);
    a.advance(&grid, &mut rec, 2020);
    assert_eq!(a.action, "static");
}

#[test]
fn the_cast_and_the_hit_of_the_server_make_the_figures_play() {
    use retro_game::state::{CurrentMap, GameState};
    use retro_protocol::ServerMessage as S;
    let m = synthetic::maps().remove(1);
    let grid = Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    let (me, foe) = (m.input, m.input + 2);
    let mut game = GameState::new(1);
    game.map = Some(CurrentMap { id: 1, plain: m.plain.clone(), grid });
    for (id, cell) in [(1, me), (2, foe)] {
        let line = Actor::character(id, "A", 1, 0, CellId(cell as u16), 1, SpriteId(10), [Color::NONE; 3], &[]);
        game.actors.insert(id, MapActor::from_protocol(&line, 0).unwrap());
    }
    game.apply(&S::read(&format!("GA;300;1;3,{foe},1001,1,")).unwrap());
    assert_eq!(game.actors[&1].action, "anim1");
    assert_ne!(game.actors[&1].direction, 1, "it turns towards the target");
    game.apply(&S::read("GA;301;1;3,0,1001,1,").unwrap());
    assert_eq!(game.actors[&1].action, "anim2", "a critical cast plays the second cast");
    game.apply(&S::read("GA;100;1;2,-5").unwrap());
    assert_eq!(game.actors[&2].action, "hit");
    assert_eq!(game.actors[&1].action, "anim2", "the caster is not hit");
}
