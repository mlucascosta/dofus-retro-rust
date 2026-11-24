//! The quest mark over an NPC: the extra clip `GX<clip>|<actor>` (`interface/clips/extra/<clip>`) is drawn above the
//! NPC while it is set, and goes away with `GX-|<actor>`. Synthetic pack, so nothing of the original is needed.

use retro_game::actors::by_actor;
use retro_game::grid::Grid;
use retro_game::resources::Resources;
use retro_game::scene::{Drawing, Scene};
use retro_game::state::GameState;
use retro_game::synthetic;
use retro_protocol::map::ActorChange;
use retro_protocol::ServerMessage as S;
use std::path::PathBuf;
use std::sync::OnceLock;

fn pack() -> &'static PathBuf {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| {
        let p = std::env::temp_dir().join(format!("retro-jogo-marca-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        synthetic::write_pack(&p).unwrap();
        p
    })
}

/// An NPC (id -1) on the map, with the extra clip in the field after the accessories (`-1` when it has no mark).
fn npc_message(clip: Option<u32>) -> S {
    let field = clip.map_or("-1".to_owned(), |c| c.to_string());
    let text = format!(
        "GM|+214;1;0;-1;7;-4;11^100;0;ff0000;2d0000;130000;0,0,0,0,0;{field};0|+300;1;0;-2;8;-4;11^100;0;0;0;0;,,,,;;0"
    );
    S::read(&text).unwrap()
}

/// Draws the NPC (id -1) of the state and returns the pieces that are the quest mark (the sheet of the clip) and the
/// others (the body).
fn draw_npc(g: &GameState, rec: &mut Resources) -> (Vec<retro_game::scene::Piece>, Vec<retro_game::scene::Piece>) {
    let mark_sheet = rec.sheet_at("interface/clips/extra/4");
    let m = &synthetic::maps()[0];
    let grid = Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    let a = &g.actors[&-1];
    let mut scene = Scene::new(742, 432, [0, 0, 0, 255]);
    by_actor(&mut scene, rec, &grid, a, 0, (0.0, 0.0));
    let mut marks = Vec::new();
    let mut body = Vec::new();
    for (_, d) in scene.items() {
        if let Drawing::Piece(p) = d {
            if Some(p.sheet) == mark_sheet {
                marks.push(p.clone());
            } else {
                body.push(p.clone());
            }
        }
    }
    (marks, body)
}

#[test]
fn an_npc_with_a_quest_mark_shows_it_over_its_head() {
    let mut rec = Resources::open(pack(), "pt").unwrap();
    let m = npc_message(Some(4));
    let S::MapActors(v) = &m else { panic!("{m:?}") };
    assert!(matches!(v[0], ActorChange::Enter(_)));
    let mut g = GameState::new(1);
    g.apply(&m);
    assert_eq!(g.actors[&-1].extra_clip, Some(4));

    let (marks, body) = draw_npc(&g, &mut rec);
    assert_eq!(marks.len(), 1, "one quest mark over the NPC");
    let mark = &marks[0];
    assert_eq!(mark.crop.2, 6);
    assert_eq!(mark.crop.3, 14);
    // above the body: the bottom of the mark sits a little over the top of the body's frame
    assert!(!body.is_empty(), "the body is drawn too");
    if let Some(b) = body.first() {
        let head_top = b.y - b.anchor.1 * b.scale.1.abs() / b.zoom;
        let bottom = mark.y + (mark.crop.3 as f32 - mark.anchor.1) / mark.zoom;
        assert!(bottom < head_top, "mark bottom {bottom} above the head {head_top}");
        assert!((head_top - bottom - 2.0).abs() < 0.01, "2 pixels of gap");
        // centered on the body
        let cx = mark.x + (mark.crop.2 as f32 / 2.0 - mark.anchor.0) / mark.zoom;
        assert!((cx - b.x).abs() < 0.01, "centered: {cx} against {}", b.x);
    }
}

#[test]
fn without_a_mark_there_is_no_mark_piece() {
    let mut rec = Resources::open(pack(), "pt").unwrap();
    let mut g = GameState::new(1);
    g.apply(&npc_message(None));
    assert_eq!(g.actors[&-1].extra_clip, None);
    let (marks, body) = draw_npc(&g, &mut rec);
    assert!(marks.is_empty());
    assert!(!body.is_empty(), "the body is still drawn");
}

#[test]
fn the_extra_clip_message_turns_the_mark_on_and_off() {
    let mut rec = Resources::open(pack(), "pt").unwrap();
    let mut g = GameState::new(1);
    g.apply(&npc_message(None));
    assert!(draw_npc(&g, &mut rec).0.is_empty());

    g.apply(&S::read("GX4|-1").unwrap());
    assert_eq!(draw_npc(&g, &mut rec).0.len(), 1, "GX4 puts the mark on");

    g.apply(&S::read("GX-|-1").unwrap());
    assert!(draw_npc(&g, &mut rec).0.is_empty(), "GX- takes it off");
}
