//! C13 (map), C15 (painted sprites), C16 (mount and accessories), per-frame events and C21 (sound choice), with the
//! synthetic pack. The reference images are generated here and checked through invariants (position, order,
//! color): nothing binary is stored.

use retro_data::png::Image;
use retro_data::sheet::{Event, FrameEvent, FramePlacement, SheetAnimation};
use retro_game::actors::{MapActor, Mount};
use retro_game::animation::{select, Animator, Trigger};
use retro_game::compositor::{CpuCompositor, Painter};
use retro_game::grid::Grid;
use retro_game::resources::Resources;
use retro_game::scene::{layer, DrawOrder, Drawing, Scene};
use retro_game::sound::SoundCommand;
use retro_game::state::{GameState, Output};
use retro_game::synthetic::{self, AnimationBuilder, Screen};
use retro_protocol::ids::*;
use retro_protocol::map::{Actor, ActorChange};
use retro_protocol::ServerMessage as S;
use std::path::PathBuf;
use std::sync::OnceLock;

fn pack() -> &'static PathBuf {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| {
        let p = std::env::temp_dir().join(format!("retro-jogo-desenho-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        synthetic::write_pack(&p).unwrap();
        p
    })
}

fn resources() -> Resources {
    Resources::open(pack(), "pt").unwrap()
}

fn near(a: [u8; 4], b: [u8; 3], tol: i32) -> bool {
    (0..3).all(|i| (i32::from(a[i]) - i32::from(b[i])).abs() <= tol)
}

fn point(img: &Image, x: f32, y: f32) -> [u8; 4] {
    img.point(x.round() as u32, y.round() as u32).unwrap()
}

fn has_color_near(img: &Image, x: f32, y: f32, color: [u8; 4]) -> bool {
    (-2..=2).any(|dy| {
        (-2..=2).any(|dx| img.point((x.round() as i32 + dx) as u32, (y.round() as i32 + dy) as u32) == Some(color))
    })
}

fn draw(scene: &Scene, rec: &mut Resources) -> Image {
    let mut c = CpuCompositor::default();
    c.draw(scene, rec).clone()
}

// ---------------------------------------------------------------- C13

#[test]
fn map_drawn_with_ground_objects_and_order() {
    let mut rec = resources();
    let m = &synthetic::maps()[0];
    let g = Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    let mut scene = Scene::new(742, 432, [0, 0, 0, 255]);
    let missing = retro_game::scene::for_map(&mut scene, &mut rec, &m.plain, 0, 1, (0.0, 0.0));
    assert_eq!(missing, 0);
    let items = scene.items();
    assert_eq!(items[0].0.layer, layer::BACKGROUND, "the background comes first");
    assert!(items.windows(2).all(|w| w[0].0 <= w[1].0), "order: layer and depth");
    let img = draw(&scene, &mut rec);
    let mut checked = [0; 4];
    for (i, c) in m.plain.cells.iter().enumerate() {
        let k = c.fields();
        let (x, y) = g.center(i as i32);
        if !(30.0..710.0).contains(&x) || !(40.0..400.0).contains(&y) {
            continue;
        }
        // points covered by a tree of another cell (in front) are not checked
        let covered = m.plain.cells.iter().enumerate().any(|(j, f)| {
            let (fx, fy) = g.center(j as i32);
            j != i && j > i && f.fields().object2 != 0 && (fx - x).abs() <= 24.0 && (-66.0..=2.0).contains(&(y - fy))
        });
        if covered {
            continue;
        }
        if k.object1 == 0 && k.object2 == 0 && k.slope == 1 {
            let expected = if k.ground == 1 { [96, 160, 80] } else { [170, 160, 140] };
            assert!(near(point(&img, x, y), expected, 2), "cell {i}: {:?}", point(&img, x, y));
            checked[0] += 1;
        }
        if k.object2 == 10 {
            // tree top 42 px above the center; trunk 10 px above
            assert!(near(point(&img, x, y - 42.0), [40, 130, 50], 2), "tree top on cell {i}");
            assert!(near(point(&img, x, y - 10.0), [110, 70, 30], 2), "trunk on cell {i}");
            checked[1] += 1;
        }
        if k.object1 == 11 {
            let p = point(&img, x, y - 6.0);
            assert!(near(p, [130, 130, 140], 2) || near(p, [110, 110, 120], 2), "stone on cell {i}: {p:?}");
            checked[2] += 1;
        }
        if k.slope == 3 {
            // ramp: stopped on the slope frame (3 → frame 2, color 160), shifted 2 px
            assert!(near(point(&img, x, y + 2.0), [160, 150, 90], 2), "ramp on cell {i}");
            checked[3] += 1;
        }
    }
    assert!(checked.iter().all(|n| *n > 0), "{checked:?}");
}

#[test]
fn random_frame_is_deterministic() {
    let mut rec = resources();
    let m = &synthetic::maps()[0];
    let make = |rec: &mut Resources, seed: u64, t: u64| {
        let mut c = Scene::new(742, 432, [0, 0, 0, 255]);
        retro_game::scene::for_map(&mut c, rec, &m.plain, t, seed, (0.0, 0.0));
        draw(&c, rec)
    };
    let a = make(&mut rec, 7, 0);
    assert_eq!(a, make(&mut rec, 7, 0), "same seed, same image");
    assert_ne!(a, make(&mut rec, 8, 0), "another seed rolls other flower frames");
    assert_ne!(a, make(&mut rec, 7, 300), "the flowers animate over time");
    let b = make(&mut rec, 7, 1000); // 4 frames per second, 4 frames: back to the start
    assert_eq!(a, b);
}

// ---------------------------------------------------------------- compositor: flip, rotation, scale

fn test_sheet() -> (Resources, retro_game::resources::SheetId) {
    let root = pack().join("teste-compositor");
    let mut t = Screen::new(4, 2);
    t.rect(0, 0, 2, 2, [255, 0, 0, 255], None);
    t.rect(2, 0, 2, 2, [0, 0, 255, 255], None);
    synthetic::write_sheet(
        &root.join("figuras/999"),
        "teste",
        1.0,
        false,
        &[AnimationBuilder::new("raiz", (0.0, 0.0), vec![t])],
    )
    .unwrap();
    let mut rec = Resources::open(&root, "pt").unwrap();
    let f = rec.sprite(999).unwrap();
    (rec, f)
}

#[test]
fn flip_rotation_and_scale() {
    let (mut rec, f) = test_sheet();
    let mut draw_with = |scale: (f32, f32), rotation: u8| {
        let mut p = rec.piece(f, 0, 0).unwrap();
        (p.x, p.y, p.scale, p.rotation) = (10.0, 10.0, scale, rotation);
        let mut c = Scene::new(20, 20, [0, 0, 0, 0]);
        c.push(DrawOrder { layer: 0, depth: 0 }, Drawing::Piece(p));
        draw(&c, &mut rec)
    };
    let normal = draw_with((1.0, 1.0), 0);
    assert_eq!(normal.point(10, 10).unwrap(), [255, 0, 0, 255]);
    assert_eq!(normal.point(13, 11).unwrap(), [0, 0, 255, 255]);
    assert_eq!(normal.point(14, 10).unwrap()[3], 0);
    let flip = draw_with((-1.0, 1.0), 0);
    assert_eq!(flip.point(9, 10).unwrap(), [255, 0, 0, 255], "flip: the red goes to the left of the origin");
    assert_eq!(flip.point(6, 10).unwrap(), [0, 0, 255, 255]);
    let rotated = draw_with((1.0, 1.0), 1);
    assert_eq!(rotated.point(9, 10).unwrap(), [255, 0, 0, 255], "a quarter turn: the length becomes height");
    assert_eq!(rotated.point(9, 13).unwrap(), [0, 0, 255, 255]);
    let double = draw_with((2.0, 2.0), 0);
    assert_eq!(double.point(13, 13).unwrap(), [255, 0, 0, 255]);
    assert_eq!(double.point(17, 13).unwrap(), [0, 0, 255, 255]);
}

// ---------------------------------------------------------------- C15, C16

fn avatar(colors: [Color; 3], direction: u8, accessories: &[Option<u32>]) -> MapActor {
    let a = Actor::character(
        1,
        "Bloco",
        1,
        0,
        CellId(200),
        direction,
        SpriteId(synthetic::AVATAR_SPRITE),
        colors,
        accessories,
    );
    MapActor::from_protocol(&a, 0).unwrap()
}

fn actor_scene(rec: &mut Resources, a: &MapActor, t: u64) -> (Scene, (f32, f32)) {
    let m = &synthetic::maps()[0];
    let g = Grid::from_cells(m.plain.width, m.plain.height, &m.plain.cells);
    let mut c = Scene::new(742, 432, [0, 0, 0, 255]);
    retro_game::actors::by_actor(&mut c, rec, &g, a, t, (0.0, 0.0));
    (c, g.center(a.cell))
}

#[test]
fn sprite_painted_by_slots_and_direction() {
    let mut rec = resources();
    let colors = [Color(Some(0xff0000)), Color(Some(0x00ff00)), Color(Some(0x0000ff))];
    let a = avatar(colors, 2, &[]);
    let (c, (x, y)) = actor_scene(&mut rec, &a, 0);
    let img = draw(&c, &mut rec);
    // feet at the origin (anchor 20, 66): torso 31 px above, head 56, legs 10
    assert_eq!(point(&img, x, y - 31.0), [255, 0, 0, 255], "slot 1: torso");
    assert_eq!(point(&img, x, y - 54.0), [0, 255, 0, 255], "slot 2: head");
    assert_eq!(point(&img, x - 4.0, y - 10.0), [0, 0, 255, 255], "slot 3: leg");
    // no colors: the base drawing
    let (c, _) = actor_scene(&mut rec, &avatar([Color::NONE; 3], 2, &[]), 0);
    assert_eq!(point(&draw(&c, &mut rec), x, y - 31.0), [200, 200, 200, 255]);
    // direction 0 (R) has the eye on the right; direction 4 (R flipped) on the left
    let eye = |rec: &mut Resources, d: u8, dx: f32| {
        let (c, _) = actor_scene(rec, &avatar([Color::NONE; 3], d, &[]), 0);
        point(&draw(&c, rec), x + dx, y - 54.0)
    };
    assert_eq!(eye(&mut rec, 0, 5.5), [20, 20, 24, 255]);
    assert_eq!(eye(&mut rec, 4, -5.5), [20, 20, 24, 255]);
    assert_ne!(eye(&mut rec, 4, 5.5), [20, 20, 24, 255]);
}

#[test]
fn accessory_at_attachment_and_layered_mount() {
    let mut rec = resources();
    let a = avatar([Color::NONE; 3], 2, &[Some(synthetic::SWORD_ITEM), Some(synthetic::HAT_ITEM)]);
    let (c, (x, y)) = actor_scene(&mut rec, &a, 0);
    assert_eq!(c.count(), 3, "body, sword and hat");
    let img = draw(&c, &mut rec);
    // hat: attachment (20, 6) → 60 px above the feet; the brim is 2 px above the attachment
    assert_eq!(point(&img, x, y - 62.0), [160, 30, 30, 255]);
    assert_eq!(point(&img, x, y - 66.0), [190, 40, 40, 255]);
    // sword: attachment (30, 40) → 10 px to the right, 26 above
    assert!(has_color_near(&img, x + 10.0, y - 30.0, [210, 210, 230, 255]));
    assert!(!has_color_near(&img, x - 10.0, y - 30.0, [210, 210, 230, 255]));

    let mut mounted = avatar([Color(Some(0x112233)); 3], 2, &[]);
    mounted.mount =
        Some(Mount { sprite: synthetic::MOUNT_SPRITE, colors: [Color(Some(0x804020)), Color::NONE, Color::NONE] });
    let (c, _) = actor_scene(&mut rec, &mounted, 0);
    let folders: Vec<String> = c
        .items()
        .iter()
        .filter_map(|(_, d)| match d {
            Drawing::Piece(p) => Some(rec.sheet(p.sheet).folder.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(folders.len(), 3);
    assert!(folders[0].ends_with("figuras/20") && folders[2].ends_with("figuras/20"), "{folders:?}");
    assert!(folders[1].ends_with(&format!("chevauchor/{}", synthetic::RIDER)), "rider in the middle: {folders:?}");
    let rider = match c.items()[1].1 {
        Drawing::Piece(p) => p.y,
        _ => unreachable!(),
    };
    assert_eq!(rider, y - 24.0, "the rider sits on the saddle (attachment 0 of the back layer)");
    let img = draw(&c, &mut rec);
    assert_eq!(point(&img, x - 10.0, y - 20.0), [0x80, 0x40, 0x20, 255], "mount body painted by slot 1");
}

// ---------------------------------------------------------------- events and animation

#[test]
fn events_per_frame() {
    let mut anim = SheetAnimation {
        name: "x".into(),
        action: "x".into(),
        direction: String::new(),
        layer: None,
        width: 1,
        height: 1,
        anchor: (0.0, 0.0),
        anchor_checked: true,
        frames: vec![FramePlacement { page: 0, x: 0, y: 0 }; 4],
        events: vec![
            FrameEvent { frame: 1, event: Event::Sound { name: "a".into(), sound: Some("efeito_sonoro/1".into()) } },
            FrameEvent { frame: 3, event: Event::Remove },
        ],
        attachments: Default::default(),
        random: false,
        number: None,
    };
    let mut a = Animator::new(0, true);
    assert!(a.advance(&anim, 10.0, 0).is_empty());
    assert_eq!(a.advance(&anim, 10.0, 150).len(), 1, "frame 1: sound");
    assert_eq!(a.advance(&anim, 10.0, 350), vec![Trigger::Remove]);
    assert_eq!(a.advance(&anim, 10.0, 550).len(), 1, "back to the start and plays again");
    assert_eq!(a.frame(&anim, 10.0, 550), 1);
    // no loop: reaches the end and stops on the last frame
    let mut b = Animator::new(0, false);
    let ev = b.advance(&anim, 10.0, 1000);
    assert_eq!(ev.last(), Some(&Trigger::End));
    assert_eq!(b.frame(&anim, 10.0, 5000), 3);
    assert!(b.advance(&anim, 10.0, 6000).is_empty());
    // stop: freezes on the frame
    anim.events = vec![FrameEvent { frame: 2, event: Event::Stop }];
    let mut c = Animator::new(0, true);
    assert_eq!(c.advance(&anim, 10.0, 900), vec![Trigger::Stop]);
    assert_eq!(c.frame(&anim, 10.0, 5000), 2);
    // animation choice: direction 3 uses F flipped
    let rec = {
        let mut r = resources();
        let f = r.sprite(synthetic::AVATAR_SPRITE).unwrap();
        let (i, flip) = select(r.sheet(f), "walk", 3, "").unwrap();
        assert_eq!((r.sheet(f).animations[i].name.as_str(), flip), ("walkF", true));
        r
    };
    drop(rec);
}

// ---------------------------------------------------------------- game state and C21

#[test]
fn state_walks_reports_end_and_plays_sounds() {
    let mut rec = resources();
    let mut e = GameState::new(3);
    let maps = synthetic::maps();
    let me = Actor::character(
        5,
        "Eu",
        1,
        0,
        CellId(maps[0].input as u16),
        1,
        SpriteId(synthetic::AVATAR_SPRITE),
        [Color::NONE; 3],
        &[],
    );
    e.me = Some(5);
    let s = e.apply(&S::MapData { map: MapId(1001), data: MapDate("sintetico".into()), key: MapKey("00".into()) });
    assert!(matches!(&s[..], [Output::LoadMap { .. }]));
    let plain = rec.map(1001, Some("sintetico")).unwrap();
    let s = e.map_loaded(&rec, plain);
    assert!(s.contains(&Output::Send(retro_protocol::ClientMessage::RequestMapContent)));
    let musics: Vec<&SoundCommand> = s
        .iter()
        .filter_map(|x| match x {
            Output::Sound(c) => Some(c),
            _ => None,
        })
        .collect();
    assert!(matches!(musics[0], SoundCommand::Music { id, looped: true, .. } if id == "musica/1"));
    assert!(matches!(musics[1], SoundCommand::AmbienceBackground { sounds } if sounds.len() == 1));
    e.apply(&S::MapActors(vec![ActorChange::Enter(me)]));
    // click on a far cell: requests a path
    let target = maps[0].input + 4;
    let s = e.click_cell(target);
    let Output::Send(retro_protocol::ClientMessage::RequestMove(path)) = &s[0] else { panic!("{s:?}") };
    // the server confirms: walks
    let text = format!("a{}{}", retro_protocol::path::encode_cell(CellId(maps[0].input as u16)), path);
    e.apply(&S::Movement { action: 9, actor: 5, path: retro_protocol::path::MovePath::read(&text).unwrap() });
    let mut sounds = 0;
    let mut end = None;
    for t in (0..10_000).step_by(16) {
        for x in e.advance(&mut rec, t) {
            match x {
                Output::Sound(SoundCommand::Effect { .. }) => sounds += 1,
                Output::Send(m) => end = Some((t, m)),
                _ => {}
            }
        }
        if end.is_some() {
            break;
        }
    }
    let (t, m) = end.expect("reported the end");
    assert_eq!(m, retro_protocol::ClientMessage::ActionFinished(9));
    assert!(t > 500, "took time walking: {t} ms");
    assert!(sounds >= 2, "steps played: {sounds}");
    assert_eq!(e.own_actor().unwrap().cell, target);
    // map 1002: music 2; same ambience, no change
    let rec2 = resources();
    let s = e.map_loaded(&rec2, rec2.map(1002, None).unwrap());
    let sounds: Vec<_> = s.iter().filter(|x| matches!(x, Output::Sound(_))).collect();
    assert_eq!(sounds.len(), 1);
    // map 1003: zero and zero, nothing changes
    let s = e.map_loaded(&rec2, rec2.map(1003, None).unwrap());
    assert!(!s.iter().any(|x| matches!(x, Output::Sound(_))));
    // sporadic ambience sound, in the rolled interval (4 to 9 s)
    let mut d = retro_game::sound::SoundDirector::new(1);
    d.map_loaded(&rec2, retro_data::sound::MapTrack { music: None, ambience: Some(1) }, 0);
    assert!(d.advance(&rec2, 3_999).is_empty());
    let n: usize = (4_000..=9_000).step_by(100).map(|t| d.advance(&rec2, t).len()).sum();
    assert_eq!(n, 1);
}
