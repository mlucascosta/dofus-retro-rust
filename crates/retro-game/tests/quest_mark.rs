//! The quest mark over an NPC: the extra clip `GX<clip>|<actor>` (`interface/clips/extra/<clip>`) is drawn above the
//! NPC while it is set, and goes away with `GX-|<actor>`. Synthetic pack, so nothing of the original is needed.

use retro_game::actors::by_actor;
use retro_game::grid::Grid;
use retro_game::resources::Resources;
use retro_game::scene::{Drawing, Scene};
use retro_game::state::GameState;
use retro_game::synthetic::{self, AnimationBuilder, Screen};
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
        // the synthetic NPC has 6 transparent rows over its head (the head starts at row 6 of the 72-row frame):
        // the mark sits over the visible head, not over the top of the crop
        let head_top = b.y - (b.anchor.1 - 6.0) * b.scale.1.abs() / b.zoom;
        // the mark's last painted row is 12 of its 14-row crop: the visible bottom is 13
        let bottom = mark.y + (13.0 - mark.anchor.1) / mark.zoom;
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

/// A pack whose NPC frame has `empty` transparent rows over the head: the mark goes over the visible head, not over
/// the top of the crop.
#[test]
fn the_mark_goes_over_the_visible_head_not_the_crop_top() {
    let dir = std::env::temp_dir().join(format!("retro-jogo-marca-topo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    synthetic::write_pack(&dir).unwrap();
    let empty = 11u32;
    let mut frame = Screen::new(40, 72);
    frame.rect(12, empty as i32, 16, 40, [200, 200, 200, 255], None);
    let anims: Vec<AnimationBuilder> = ["S", "R", "L", "F", "B"]
        .iter()
        .map(|d| AnimationBuilder::new(format!("static{d}"), (20.0, 66.0), vec![frame.clone()]))
        .collect();
    synthetic::write_sheet(&dir.join("figuras/11"), "sintetico/npc", 12.0, true, &anims).unwrap();

    let mut rec = Resources::open(&dir, "pt").unwrap();
    let mut g = GameState::new(1);
    g.apply(&npc_message(Some(4)));
    let (marks, body) = draw_npc(&g, &mut rec);
    let (mark, b) = (&marks[0], &body[0]);
    let head_top = b.y - (b.anchor.1 - empty as f32) * b.scale.1.abs() / b.zoom;
    let bottom = mark.y + (13.0 - mark.anchor.1) / mark.zoom;
    assert!((head_top - bottom - 2.0).abs() < 0.01, "2 pixels above the visible head: {bottom} against {head_top}");
}
