//! The synthetic pack opens with the real pack readers (sheets, map graphics, sounds, lang, layouts).

use retro_data::map_graphics::{map_pieces, MapGraphics};
use retro_data::pack::DataPack;
use retro_data::sheet::FrameSheet;
use retro_data::sound::SoundIndex;
use retro_game::grid::Grid;
use retro_game::synthetic;

pub fn temp_folder(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("retro-jogo-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

#[test]
fn synthetic_pack_opens_with_real_readers() {
    let root = temp_folder("pacote");
    synthetic::write_pack(&root).unwrap();
    let pack = DataPack::open(&root).unwrap();
    assert!(pack.resource("figura/10").is_some());
    let avatar = FrameSheet::open(&root.join("figuras/10")).unwrap();
    assert_eq!(avatar.animations.len(), 15);
    let walk = avatar.animation("walkR").unwrap();
    assert_eq!(walk.frames.len(), 4);
    assert_eq!(FrameSheet::sounds(walk).count(), 2);
    assert!(walk.attachments.contains_key("2"));
    let (base, mask) = avatar.page(0).unwrap();
    let mask = mask.expect("avatar is painted");
    let q = avatar.frame(&mask, walk, 0).unwrap();
    // head (slot 2), torso (slot 1), legs (slot 3)
    assert_eq!(avatar.point_slot(q.point(20, 10).unwrap()), Some(2));
    assert_eq!(avatar.point_slot(q.point(20, 35).unwrap()), Some(1));
    assert_eq!(avatar.point_slot(q.point(15, 55).unwrap()), Some(3));
    assert!(base.width > 0);
    let mount = FrameSheet::open(&root.join("figuras/20")).unwrap();
    assert!(mount.animation("walkS_Front").is_some() && mount.animation("walkS_Back").is_some());
    let g = MapGraphics::open(&root).unwrap();
    assert_eq!(g.count(), 7);
    let sounds = SoundIndex::read(&std::fs::read_to_string(root.join("sons/sons.json")).unwrap()).unwrap();
    assert_eq!(sounds.music(1).unwrap().file.as_deref(), Some("sons/musicas/musica1.wav"));
    for m in synthetic::maps() {
        let pieces = map_pieces(&m.plain);
        assert!(pieces.iter().all(|p| g.locate(p).is_some()), "every piece has a graphic");
        let grid = Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
        for &c in m.exits.keys() {
            assert!(grid.walkable(c, false) && !grid.on_edge(c), "exit {c} of map {}", m.plain.id);
        }
        assert!(grid.walkable(m.input, false));
    }
    let _ = std::fs::remove_dir_all(&root);
}
