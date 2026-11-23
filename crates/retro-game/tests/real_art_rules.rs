//! Rules found with the real art (`ESPECIFICACOES/16-interface-do-pacote.md` §6), checked with synthetic data:
//! template masks, the key color of the skins, the glyph atlas of a pack font.

use retro_data::font_atlas::FontAtlas;
use retro_data::png::{self, Image};
use retro_game::compositor::{CpuCompositor, Painter};
use retro_game::resources::{Resources, PROGRAM_FOLDER};
use retro_game::scene::{is_key, paint_key, Scene};
use retro_game::synthetic;
use retro_game::template::{self, Fills};
use serde_json::json;

fn pack(name: &str) -> (std::path::PathBuf, Resources) {
    let p = std::env::temp_dir().join(format!("retro-real-art-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    synthetic::write_pack(&p).unwrap();
    let r = Resources::open(&p, "pt").unwrap();
    (p, r)
}

fn panel(depth: u32, x: f64) -> serde_json::Value {
    json!({"nome": null, "profundidade": depth, "tipo": "StylizedRectangle", "simbolo": 1, "x": x, "y": 0.0,
        "escala": [1.0, 1.0], "giro": [0.0, 0.0], "caixa": [x, 0.0, x + 100.0, 100.0], "largura": 100.0,
        "altura": 100.0, "tamanho": [100.0, 100.0], "parametros": {}, "cor": null, "arte": null})
}

#[test]
fn a_mask_clips_the_depths_it_covers_and_is_not_drawn() {
    let (root, mut rec) = pack("mask");
    let mask = json!({"nome": null, "profundidade": 1, "tipo": "forma", "simbolo": 2, "x": 0.0, "y": 0.0,
        "escala": [1.0, 1.0], "giro": [0.0, 0.0], "caixa": [10.0, 10.0, 30.0, 30.0], "largura": 20.0, "altura": 20.0,
        "tamanho": null, "parametros": {}, "cor": null, "arte": null, "mascara_ate": 5});
    let layout = json!({"formato": "leiaute-1", "tela": "Mask", "quadros": 1,
        "componentes": [mask, panel(2, 0.0), panel(9, 200.0)]});
    let folder = root.join(PROGRAM_FOLDER).join("moldes");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("T_Mask.json"), layout.to_string()).unwrap();

    let background = [1, 2, 3, 255];
    let mut scene = Scene::new(320, 120, background);
    let placed = template::draw(&mut scene, &mut rec, "T_Mask", (0.0, 0.0), &Fills::default(), 0).unwrap();
    assert_eq!(placed.len(), 2, "the mask is not a placed component");
    let img = CpuCompositor::default().draw(&scene, &mut rec).clone();
    let at = |x: u32, y: u32| img.point(x, y).unwrap();
    assert_ne!(at(20, 20), background, "inside the mask the panel shows");
    assert_eq!(at(60, 60), background, "outside the mask the panel is clipped");
    assert_eq!(at(5, 5), background, "outside the mask the panel is clipped");
    assert_ne!(at(250, 50), background, "a depth above the mask range is not clipped");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_key_color_is_pure_magenta_and_its_neighbours() {
    assert!(is_key([255, 0, 255, 255]));
    assert!(is_key([240, 20, 230, 128]));
    // the lighter and the darker edge of a skin are shades of the key
    assert!(is_key([255, 101, 255, 255]));
    assert!(is_key([154, 0, 154, 255]));
    assert_eq!(paint_key([255, 0, 255, 200], 0xFF_66_00), [255, 102, 0, 200]);
    assert_eq!(paint_key([154, 0, 154, 255], 0xFF_66_00), [154, 62, 0, 255], "a darker key, a darker color");
    assert_eq!(paint_key([255, 255, 255, 255], 0xFF_66_00), [255, 255, 255, 255], "towards white");
    assert!(!is_key([255, 255, 255, 255]));
    assert!(!is_key([255, 102, 0, 255]));
    assert!(!is_key([0, 0, 255, 255]));
}

#[test]
fn a_font_atlas_gives_glyphs_and_widths() {
    let folder = std::env::temp_dir().join(format!("retro-font-atlas-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut page = Image::new(16, 8);
    page.paint(1, 1, [255, 255, 255, 255]);
    std::fs::write(folder.join("Font9-10.png"), png::write(&page)).unwrap();
    let atlas = json!({"formato": "fonte-1", "fonte": "Font9", "tamanho": 10, "linha": 13, "subida": 10,
        "pagina": "Font9-10.png",
        "glifos": {"65": [1, 1, 5, 7, 0, 3, 6.0], "63": [7, 1, 4, 7, 0, 3, 5.0], "32": [0, 0, 0, 0, 0, 0, 3.0]}});
    std::fs::write(folder.join("Font9-10.json"), atlas.to_string()).unwrap();

    let f = FontAtlas::open(&folder, "Font9", 10).unwrap();
    assert_eq!((f.size, f.line, f.ascent), (10, 13.0, 10.0));
    assert_eq!(f.glyph('A').unwrap().advance, 6.0);
    assert_eq!(f.glyph('Z').unwrap().advance, 5.0, "a missing character falls back to `?`");
    assert_eq!(f.width("A A"), 15.0);
    assert!(FontAtlas::open(&folder, "Font9", 11).is_err(), "another size is another atlas");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn lang_marks_in_fixed_labels() {
    use retro_game::texts::fixed_label;
    assert_eq!(fixed_label("missão{~ps}"), "Missão");
    assert_eq!(fixed_label("está morto{~fa}!"), "Está morto!");
    assert_eq!(fixed_label("Vila{~ps} e dia{~ss}"), "Vila e dias");
    assert_eq!(fixed_label("#1{~1d }#2{~2h }"), "#1d #2h ");
    assert_eq!(fixed_label("aberto {~p"), "Aberto {~p");
    assert_eq!(fixed_label(""), "");
}

#[test]
fn tab_skins_take_the_style_colors_in_their_drawn_parts() {
    use retro_game::scene::paint_tone;
    let colors = (0xBE_B9_98, 0xDA_D8_B8);
    // the full background hue takes the background color; a darker point of the gradient stays darker
    assert_eq!(paint_tone([0x99, 0x33, 0x00, 255], colors), [0xBE, 0xB9, 0x98, 255]);
    let dark = paint_tone([0x7B, 0x29, 0x00, 255], colors);
    assert!(dark[0] < 0xBE && dark[1] < 0xB9 && dark[3] == 255);
    // the border gray takes the border color, keeping the transparency
    assert_eq!(paint_tone([0xCC, 0xCC, 0xCC, 128], colors), [0xDA, 0xD8, 0xB8, 128]);
    // anything else stays: the red edge of the skin, the key color, white
    for c in [[0x99, 0x00, 0x00, 255], [255, 0, 255, 255], [255, 255, 255, 255]] {
        assert_eq!(paint_tone(c, colors), c);
    }
}

#[test]
fn server_notices_go_to_the_chat_without_tags() {
    use retro_game::state::GameState;
    use retro_protocol::ServerMessage as S;
    let mut game = GameState::new(1);
    game.apply(&S::ServerNotice("<font color='#B9121B'>Servidor de teste</font>".into()));
    game.show_notices();
    assert_eq!(game.chat.last().map(|l| l.shown()), Some("Servidor de teste".to_owned()));
}
