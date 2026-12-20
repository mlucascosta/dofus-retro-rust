//! The frames of a ground symbol are slopes or texture variants, never an animation.

use retro_game::resources::Resources;
use retro_game::scene::{layer, Scene};
use retro_game::synthetic;

#[test]
fn flat_ground_with_several_frames_does_not_change_over_time() {
    let root = std::env::temp_dir().join(format!("retro-ground-frames-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    synthetic::write_pack(&root).unwrap();
    let mut rec = Resources::open(&root, "pt").unwrap();
    let mut map = synthetic::maps()[0].plain.clone();
    // ground symbol 3 has four frames; the cell lies flat (slope 1), as most of the ground does
    for cell in map.cells.iter_mut() {
        let mut f = cell.fields();
        if f.ground == 3 {
            f.slope = 1;
            *cell = retro_data::map::Cell::build(&f);
        }
    }
    assert!(map.cells.iter().any(|c| c.fields().ground == 3), "the map has the multi-frame ground");
    let ground_at = |rec: &mut Resources, t: u64| {
        let mut scene = Scene::new(742, 432, [0, 0, 0, 255]);
        retro_game::scene::for_map(&mut scene, rec, &map, t, 7, (0.0, 0.0));
        scene
            .items()
            .iter()
            .filter(|(order, _)| order.layer == layer::GROUND)
            .map(|(_, d)| format!("{d:?}"))
            .collect::<Vec<_>>()
    };
    let first = ground_at(&mut rec, 0);
    assert!(!first.is_empty());
    for t in [100, 250, 600, 1000] {
        assert_eq!(first, ground_at(&mut rec, t), "the ground at {t} ms");
    }
}
