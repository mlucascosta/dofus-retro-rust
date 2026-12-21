//! Frames without server or window (`client --shot`), here with the synthetic pack.

use retro_data::png::Image;
use retro_game::grid::Grid;
use retro_game::resources::Resources;
use retro_game::shot::{frames, ShotOptions};
use retro_game::{synthetic, synthetic_ui};

fn has_near(img: &Image, x: f32, y: f32, color: [u8; 3], r: i32) -> bool {
    (-r..=r).any(|dy| {
        (-r..=r).any(|dx| img.point((x as i32 + dx) as u32, (y as i32 + dy) as u32).is_some_and(|p| p[..3] == color))
    })
}

#[test]
fn map_and_fight_frames() {
    let pack = std::env::temp_dir().join(format!("retro-game-frames-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pack);
    synthetic::write_pack(&pack).unwrap();
    let mut rec = Resources::open(&pack, "pt").unwrap();
    let m = &synthetic::maps()[0];
    let g = Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    let o = ShotOptions {
        map: m.plain.id,
        cell: Some(m.input),
        sprite: None,
        fight: true,
        now_ms: 0,
        effect: None,
        classes: false,
    };
    let f = frames(&mut rec, &o).unwrap();
    let names: Vec<&str> = f.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "screen-login.png",
            "screen-characters.png",
            "map-1001.png",
            "fight-1001-placement.png",
            "fight-1001-turn.png",
            "fight-1001-spell.png",
            "fight-1001-sheet.png",
            "fight-1001-challenge.png",
            "fight-1001-challenges-closed.png",
            "screen-servers.png",
            "screen-creation.png",
            "screen-nickname.png",
            "screen-queue.png",
            "window-attributes.png",
            "window-spells.png",
            "window-inventory.png",
            "guild.png",
            "world-map.png",
            "emote-sentado.png",
            "group.png",
            "amigos.png",
            "oficios.png",
            "oficios-receitas.png",
            "oficios-opcoes.png",
            "missoes.png",
            "dialogo.png",
            "nivel.png",
            "shop.png",
            "trade.png",
            "banco.png",
            "colheita.png",
            "bancada.png"
        ]
    );
    assert!(f.iter().all(|(_, i)| (i.width, i.height) == (742, 556)));
    // the login screens come from the pack: login button skin, character slot background
    let has = |img: &Image, c: [u8; 4]| img.rgba.chunks(4).any(|p| p == c);
    assert!(has(&f[0].1, synthetic_ui::LOGIN_BUTTON), "login button skin from the pack");
    assert!(has(&f[1].1, synthetic_ui::SLOT_BACK), "character slot from the pack");
    // the map frame has the game bar of the pack (its tinted background)
    let t = synthetic_ui::BANNER_TINT;
    assert!(has(&f[2].1, [t[0], t[1], t[2], 255]), "game bar from the pack");
    let f = f[2..5].to_vec();
    // the block avatar stands on the cell (no colors: light gray torso 31 px above the feet)
    let (x, y) = g.center(m.input);
    let p = f[0].1.point(x as u32, (y - 31.0) as u32);
    assert!(has_near(&f[0].1, x, y - 31.0, [200, 200, 200], 1), "avatar on the map frame: {p:?} at {x},{y}");
    // the purple block monster shows up in both fight frames
    for (_, img) in &f[1..] {
        assert!(img.rgba.chunks(4).any(|p| p[..3] == [120, 40, 160]), "monster in the fight frames");
    }
    assert_ne!(f[1].1, f[2].1, "the turn frame shows the range instead of the placement cells");
    assert!(has(&f[2].1, synthetic_ui::EFFECT), "the spell effect plays on the target in the turn frame");
    // unknown map: a clear error
    assert!(frames(&mut rec, &ShotOptions { map: 4242, ..o }).is_err());
    let _ = std::fs::remove_dir_all(&pack);
}
