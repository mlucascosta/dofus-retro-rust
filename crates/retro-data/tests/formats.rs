//! Target formats of the art and sound families: everything built here with made-up data (squares, silence).

use retro_data::avm1::Vm;
use retro_data::destination::PlainMap;
use retro_data::effect::{Behavior, Effect, Input};
use retro_data::layout::Layout;
use retro_data::map::{Cell, CellFields, CellLayers};
use retro_data::map_graphics::{map_pieces, screen_corner, MapGraphics, MapLayer, ROTATION_SCALE};
use retro_data::pack::{DataPack, State, FAMILIES};
use retro_data::png::{self, Image};
use retro_data::sheet::{Event, FrameSheet, Layer};
use retro_data::sound::{self, SoundIndex, SoundKind};
use retro_data::swf::writer::Code;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("retro-formatos-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// Page with colored squares: one 4×4 square per frame, at (x, y).
fn page(width: u32, height: u32, squares: &[(u32, u32, [u8; 4])]) -> Image {
    let mut img = Image::new(width, height);
    for &(x, y, color) in squares {
        for dy in 0..4 {
            for dx in 0..4 {
                img.paint(x + dx, y + dy, color);
            }
        }
    }
    img
}

#[test]
fn png_round_trip_and_crop() {
    let img = page(10, 6, &[(1, 1, [200, 10, 20, 255]), (6, 2, [0, 0, 255, 128])]);
    let bytes = png::write(&img);
    assert_eq!(png::size(&bytes).unwrap(), (10, 6));
    let read = png::read(&bytes).unwrap();
    assert_eq!(read, img);
    assert_eq!(read.point(2, 2), Some([200, 10, 20, 255]));
    assert_eq!(read.visible_box(), Some((1, 1, 10, 6)));
    let r = read.crop(6, 2, 4, 4).unwrap();
    assert_eq!(r.point(0, 0), Some([0, 0, 255, 128]));
    assert!(read.crop(8, 0, 4, 4).is_none());
    assert!(png::read(b"nada disso").is_err());
}

#[test]
fn png_with_row_filters_and_palette() {
    // 2×2 palette PNG with a "sub" filter on the 2nd row, built by hand.
    use std::io::Write;
    let crc = |d: &[u8]| {
        let mut c = 0xFFFF_FFFFu32;
        for &b in d {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    };
    let tag = |out: &mut Vec<u8>, name: &[u8], body: &[u8]| {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let mut c = name.to_vec();
        c.extend_from_slice(body);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc(&c).to_be_bytes());
    };
    let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
    tag(&mut b, b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 2, 8, 3, 0, 0, 0]);
    tag(&mut b, b"PLTE", &[255, 0, 0, 0, 255, 0]);
    tag(&mut b, b"tRNS", &[255, 64]);
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&[0, 0, 1, 1, 1, 0]).unwrap(); // row 1: [0, 1]; row 2 (sub): [1, 1+0=1]
    tag(&mut b, b"IDAT", &z.finish().unwrap());
    tag(&mut b, b"IEND", &[]);
    let img = png::read(&b).unwrap();
    assert_eq!(img.point(0, 0), Some([255, 0, 0, 255]));
    assert_eq!(img.point(1, 0), Some([0, 255, 0, 64]));
    assert_eq!(img.point(0, 1), Some([0, 255, 0, 64]));
    assert_eq!(img.point(1, 1), Some([0, 255, 0, 64]));
}

fn sheet_json(extra_anim: &str) -> String {
    format!(
        r#"{{"formato":"folha-2","origem":"teste.swf","zoom":2,"quadros_por_segundo":24,
        "casas_de_cor":{{"2":1}},"chaves_da_mascara":{{"1":[255,0,0],"2":[0,255,0]}},
        "paginas":[{{"base":"base_0.png","mascara":"mascara_0.png","largura":16,"altura":8}}],
        "animacoes":[
          {{"nome":"walkR_Front","acao":"walk","direcao":"R","camada":"frente","largura":4,"altura":4,
            "ancora":[2,4],"ancora_conferida":true,"quadros":[[0,0,0],[0,4,0],[0,8,0]],
            "eventos":[{{"quadro":1,"tipo":"som","nome":"step","som":"efeito_sonoro/7"}},{{"quadro":2,"tipo":"fim"}}],
            "encaixes":{{"2:R":[[1.5,2,1,0,0,1],null,[2.5,2,1,0,0,1]]}}}},
          {{"nome":"12","acao":"12","direcao":"","largura":4,"altura":4,"ancora":[2,3],"ancora_conferida":true,
            "quadros":[[0,12,4]],"aleatorio":true,"numero":12{extra_anim}}}
        ]}}"#
    )
}

fn write_sheet(dir: &std::path::Path, json: &str) {
    std::fs::create_dir_all(dir).unwrap();
    let base = page(
        16,
        8,
        &[(0, 0, [90, 90, 90, 255]), (4, 0, [90, 90, 90, 255]), (8, 0, [90, 90, 90, 255]), (12, 4, [1, 2, 3, 255])],
    );
    let mask = page(16, 8, &[(4, 0, [0, 255, 0, 255])]);
    std::fs::write(dir.join("base_0.png"), png::write(&base)).unwrap();
    std::fs::write(dir.join("mascara_0.png"), png::write(&mask)).unwrap();
    std::fs::write(dir.join("folha.json"), json).unwrap();
}

#[test]
fn sheet_2_reads_frames_events_attachments_and_slots() {
    let dir = folder("folha");
    write_sheet(&dir, &sheet_json(""));
    let f = FrameSheet::open(&dir).unwrap();
    assert_eq!((f.zoom, f.pages.len(), f.animations.len()), (2, 1, 2));
    let a = f.animation("walkR_Front").unwrap();
    assert_eq!((a.action.as_str(), a.direction.as_str(), a.layer), ("walk", "R", Some(Layer::Front)));
    assert_eq!(a.frames.len(), 3);
    assert_eq!(a.events[1].event, Event::End);
    let sounds: Vec<_> = FrameSheet::sounds(a).collect();
    assert_eq!(sounds, vec![(1, "step", Some("efeito_sonoro/7"))]);
    let enc = &a.attachments["2:R"];
    assert!(enc[1].is_none() && enc[2].unwrap().x == 2.5);
    let (base, mask) = f.page(0).unwrap();
    let q1 = f.frame(&base, a, 1).unwrap();
    assert_eq!(q1.point(0, 0), Some([90, 90, 90, 255]));
    let m1 = f.frame(mask.as_ref().unwrap(), a, 1).unwrap();
    assert_eq!(f.point_slot(m1.point(1, 1).unwrap()), Some(2));
    assert_eq!(f.point_slot(f.frame(mask.as_ref().unwrap(), a, 0).unwrap().point(1, 1).unwrap()), None);
    let object = f.animation("12").unwrap();
    assert!(object.random && object.number == Some(12));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sheet_2_rejects_mismatches() {
    let dir = folder("folha-ruim");
    // frame outside the page
    let bad = sheet_json("").replace("[0,12,4]", "[0,14,6]");
    assert!(FrameSheet::read_metadata(&dir, &bad).is_err());
    // event after the last frame
    let bad = sheet_json("").replace(r#""quadro":2,"tipo":"fim""#, r#""quadro":3,"tipo":"fim""#);
    assert!(FrameSheet::read_metadata(&dir, &bad).is_err());
    // attachment with a different frame count
    let bad = sheet_json("").replace(",null,", ",");
    assert!(FrameSheet::read_metadata(&dir, &bad).is_err());
    // page with a name that leaves the folder
    let bad = sheet_json("").replace("\"base_0.png\"", "\"../x.png\"");
    assert!(FrameSheet::read_metadata(&dir, &bad).is_err());
    // page with a size different from the declared one
    write_sheet(&dir, &sheet_json("").replace("\"largura\":16", "\"largura\":17"));
    assert!(FrameSheet::open(&dir).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

/// MPEG-1 layer III frame, 128 kbit/s, 44.1 kHz, mono, no data (silence): 417 bytes.
fn mp3_frame() -> Vec<u8> {
    let mut q = vec![0xFF, 0xFB, 0x90, 0xC4];
    q.resize(417, 0);
    q
}

#[test]
fn mp3_frames_and_duration() {
    let q = sound::mp3_frame(&mp3_frame()).unwrap();
    assert_eq!((q.rate, q.kbps, q.channels, q.samples, q.size), (44100, 128, 1, 1152, 417));
    let mut file = b"ID3\x03\0\0\0\0\0\x02xx".to_vec();
    for _ in 0..40 {
        file.extend(mp3_frame());
    }
    let (n, ms) = sound::mp3_duration(&file).unwrap();
    assert_eq!((n, ms), (40, 40 * 1152 * 1000 / 44100));
    assert!(sound::mp3_duration(&[0u8; 100]).is_err());
}

#[test]
fn sound_index_and_map_track() {
    let t = r#"{"formato":"sons-1","sons":[
      {"id":"musica/32","tipo":"musica","numero":32,"nome":"theme.mp3","arquivo":"sons/musicas/theme.mp3","laco":true,"volume":80,"deslocamento":0,"duracao_ms":1000},
      {"id":"efeito_sonoro/7","tipo":"efeito_sonoro","numero":7,"nome":"fx.mp3","arquivo":"sons/efeitos/fx.mp3","laco":false,"volume":100},
      {"id":"efeito_sonoro/nome/Critter_Scream","tipo":"efeito_sonoro","numero":null,"nome":"Critter_Scream","arquivo":"sons/efeitos/Critter_Scream.mp3"}],
      "nomes":{"fight_plain":"musica/32","step":"efeito_sonoro/7","critter_scream":"efeito_sonoro/nome/Critter_Scream"},
      "ambientes":[{"numero":3,"fundo":["efeito_sonoro/7"],"esporadicos":[],"intervalo_min_s":15,"intervalo_max_s":30}]}"#;
    let i = SoundIndex::read(t).unwrap();
    assert_eq!(i.music(32).unwrap().volume, 80);
    assert!(i.music(32).unwrap().looped);
    assert_eq!(i.effect(7).unwrap().kind, SoundKind::Effect);
    assert_eq!(i.by_name("CRITTER_SCREAM").unwrap().number, None);
    assert_eq!(i.by_name("Step").unwrap().id, "efeito_sonoro/7");
    assert_eq!(i.ambience(3).unwrap().interval_s, (15.0, 30.0));
    assert!(SoundIndex::read(&t.replace("sons/efeitos/fx.mp3", "../fx.mp3")).is_err());
    assert!(SoundIndex::read(&t.replace("sons-1", "sons-9")).is_err());

    let mut fields = BTreeMap::new();
    fields.insert("musicId".to_owned(), "32".to_owned());
    fields.insert("ambianceId".to_owned(), "0".to_owned());
    let map = PlainMap { id: 1, width: 2, height: 2, fields, cells: vec![] };
    let track = sound::map_track(&map);
    assert_eq!((track.music, track.ambience), (Some(32), None));
}

fn cell(c: CellFields, k: CellLayers) -> Cell {
    Cell::build(&c).with_layers(&k)
}

#[test]
fn cell_rotation_and_flip_bits() {
    let k = CellLayers {
        ground_rotation: 3,
        ground_flipped: true,
        object1_rotation: 2,
        object1_flipped: true,
        object2_flipped: true,
    };
    let c = cell(
        CellFields { active: true, ground: 600, object1: 9000, object2: 8000, interactive: true, ..Default::default() },
        k,
    );
    assert_eq!(c.layers(), k);
    // the fields that already existed do not change
    let fields = c.fields();
    assert_eq!((fields.ground, fields.object1, fields.object2, fields.interactive), (600, 9000, 8000, true));
    let read = Cell::from_text(c.text().as_bytes()).unwrap();
    assert_eq!(read.layers(), k);
}

fn synthetic_map() -> PlainMap {
    let flat = |ground, o1, o2| CellFields {
        active: true,
        movement: 4,
        height: 7,
        slope: 1,
        ground,
        object1: o1,
        object2: o2,
        ..Default::default()
    };
    let nothing = CellLayers::default();
    // width 3: rows of 3 and 2 cells (indices 0-2, 3-4, 5-7)
    let cells = vec![
        cell(flat(10, 0, 0), nothing),
        cell(flat(11, 0, 0), CellLayers { ground_rotation: 1, ground_flipped: true, ..nothing }),
        cell(
            CellFields { slope: 3, ..flat(12, 50, 0) },
            CellLayers { ground_rotation: 1, object1_rotation: 1, ..nothing },
        ),
        cell(flat(10, 51, 0), CellLayers { object1_rotation: 2, object1_flipped: true, ..nothing }),
        cell(CellFields { interactive: true, ..flat(10, 0, 70) }, CellLayers { object2_flipped: true, ..nothing }),
        cell(CellFields { active: false, ..flat(10, 50, 70) }, nothing),
        cell(CellFields { height: 8, ..flat(10, 0, 0) }, nothing),
        cell(flat(0, 0, 0), nothing),
    ];
    let mut fields = BTreeMap::new();
    fields.insert("backgroundNum".to_owned(), "5".to_owned());
    PlainMap { id: 99, width: 3, height: 2, fields, cells }
}

#[test]
fn map_pieces_follow_rotation_slope_and_order_rules() {
    let pieces = map_pieces(&synthetic_map());
    let layers: Vec<_> = pieces.iter().map(|p| (p.layer, p.cell, p.number)).collect();
    use MapLayer::*;
    assert_eq!(
        layers,
        vec![
            (Background, 0, 5),
            (Ground, 0, 10),
            (Ground, 1, 11),
            (Ground, 2, 12),
            (Ground, 3, 10),
            (Ground, 4, 10),
            (Ground, 6, 10),
            (Object1, 2, 50),
            (Object1, 3, 51),
            (Object2, 4, 70),
        ]
    );
    let p = |layer, cell| *pieces.iter().find(|p| p.layer == layer && p.cell == cell).unwrap();
    // ground rotated a quarter and flipped
    let g = p(Ground, 1);
    assert_eq!((g.rotation, g.scale), (1, (-ROTATION_SCALE.0, ROTATION_SCALE.1)));
    // sloped ground: stopped on the slope frame, no rotation; an object on sloped ground does not rotate either
    let i = p(Ground, 2);
    assert_eq!((i.rotation, i.fixed_frame), (0, Some(2)));
    assert_eq!(p(Object1, 2).rotation, 0);
    // object 1 on flat ground: half turn (no scale swap) and flipped
    let o = p(Object1, 3);
    assert_eq!((o.rotation, o.scale), (2, (-1.0, 1.0)));
    // object 2: flipped, interactive, depth cell × 100
    let o2 = p(Object2, 4);
    assert_eq!((o2.scale, o2.interactive, o2.depth), ((-1.0, 1.0), true, 400));
    // position: cell 4 is the 2nd of row 1 (shifted half a cell); cell 6 rises 20 per level above 7
    assert_eq!((o2.x, o2.y), (53.0 + 26.5, 13.5));
    assert_eq!((p(Ground, 6).x, p(Ground, 6).y), (53.0, 27.0 - 20.0));
}

#[test]
fn map_graphics_find_each_piece_sheet() {
    let root = folder("graficos");
    write_sheet(&root.join("graficos-de-mapa/g1"), &sheet_json("").replace("\"numero\":12", "\"numero\":10"));
    write_sheet(&root.join("graficos-de-mapa/o1"), &sheet_json("").replace("\"numero\":12", "\"numero\":70"));
    // the background (number 5) is a ground symbol: the g2 sheet holds it, the sub-area sheet in `fundos` does not
    write_sheet(
        &root.join("graficos-de-mapa/g2"),
        &sheet_json("").replace("\"numero\":12", "\"numero\":5").replace("teste.swf", "clips/gfx/g2.swf"),
    );
    write_sheet(&root.join("graficos-de-mapa/fundos/f1"), &sheet_json("").replace("\"numero\":12", "\"numero\":5"));
    std::fs::create_dir_all(root.join("graficos-de-mapa/lixo")).unwrap();
    let g = MapGraphics::open(&root).unwrap();
    assert_eq!((g.sheets.len(), g.count()), (3, 3));
    let pieces = map_pieces(&synthetic_map());
    let found: Vec<_> = pieces.iter().filter(|p| g.locate(p).is_some()).map(|p| (p.layer, p.cell)).collect();
    use MapLayer::*;
    assert_eq!(found, vec![(Background, 0), (Ground, 0), (Ground, 3), (Ground, 4), (Ground, 6), (Object2, 4)]);
    // the background: number 5 from the ground sheet, drawn from the origin with its anchor (2, 3) at zoom 2
    let bg = pieces.iter().find(|p| p.layer == Background).unwrap();
    let (sheet, anim) = g.locate(bg).unwrap();
    assert_eq!((sheet.origin.as_str(), anim.name.as_str()), ("clips/gfx/g2.swf", "12"));
    assert_eq!(screen_corner(bg, sheet, anim), (-1.0, -1.5));
    let p = pieces.iter().find(|p| p.layer == Ground && p.cell == 3).unwrap();
    let (sheet, anim) = g.locate(p).unwrap();
    assert_eq!(anim.name, "12");
    // anchor (2, 3) at zoom 2 = (1, 1.5) original pixels
    assert_eq!(screen_corner(p, sheet, anim), (p.x - 1.0, p.y - 1.5));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn effect_and_layout() {
    let e = Effect::read(r#"{"formato":"efeito-1","tipo":"orientado","entradas":["origem","destino","nivel"],"sinais":[],"clipes_criados":[],"duracao_quadros":30}"#).unwrap();
    assert_eq!(e.behavior, Behavior::Oriented);
    assert_eq!(e.inputs, vec![Input::Origin, Input::Destination, Input::Level]);
    assert!(e.needs_engine);
    assert_eq!(e.duration_frames, 30);
    let p = Effect::read(r#"{"formato":"efeito-1","tipo":"particulas","entradas":[],"sinais":["aleatorio","onEnterFrame"],"clipes_criados":["faisca"],"precisa_do_motor":true}"#).unwrap();
    assert_eq!((p.behavior, p.created_clips.len()), (Behavior::Particles, 1));
    assert!(Effect::read(r#"{"formato":"efeito-1","tipo":"magia"}"#).is_err());

    let l = Layout::read(r#"{"formato":"leiaute-1","tela":"Teste","quadros":1,"componentes":[
        {"nome":"btnOk","profundidade":3,"tipo":"Button","simbolo":9,"x":10,"y":20,"escala":[1,1],"caixa":[10,20,90,40],"largura":80,"altura":20},
        {"nome":null,"profundidade":1,"tipo":"forma","x":0,"y":0,"caixa":null,"largura":0,"altura":0}]}"#)
    .unwrap();
    assert_eq!(l.screen, "Teste");
    let b = l.component("btnOk").unwrap();
    assert_eq!((b.kind.as_str(), b.x, b.width, b.bounds), ("Button", 10.0, 80.0, Some([10.0, 20.0, 90.0, 40.0])));
    assert_eq!(l.components[1].name, None);
}

#[test]
fn document_writes_fields_to_this() {
    // this.titulo = "Carta"; this.paginas = new Array(); this.paginas[0] = "um"
    let mut c = Code::new();
    c.text("this").read_variable().text("titulo").text("Carta").write_member();
    c.text("this").read_variable().text("paginas").int(0).text("Array").new_object().write_member();
    c.text("this").read_variable().text("paginas").read_member().int(0).text("um").write_member();
    let mut m = Vm::new();
    m.run(&c.end()).unwrap();
    let v = m.variables();
    assert_eq!(v["titulo"].as_text(), Some("Carta"));
    let retro_data::AvmValue::List(pages) = &v["paginas"] else { panic!("paginas is not a list: {:?}", v["paginas"]) };
    assert_eq!(pages[0].as_text(), Some("um"));
}

#[test]
fn pack_with_families_failures_and_completeness() {
    let root = folder("completude");
    let t = r#"{"formato":"pacote-1","versao_do_jogo":"1.39.8","gerado_em":"","recursos":[
      {"id":"figura/1","tipo":"figura","caminho":"figuras/1","origem":"clips/sprites/1.swf","familia":"figuras","estado":"convertido"},
      {"id":"figura/2","tipo":"figura","caminho":"figuras/2","origem":"clips/sprites/2.swf","familia":"figuras","estado":"falhou","motivo":"no frames"},
      {"id":"item/1/2","tipo":"item","caminho":"itens/1/2","origem":"clips/items/1/2.swf","familia":"itens","estado":"pendente"}]}"#;
    let p = DataPack::read_index(&root, t).unwrap();
    assert_eq!(p.resource("figura/2").unwrap().state, State::Failed("no frames".into()));
    assert_eq!(p.pending().count(), 2);
    let c = p.completeness();
    assert_eq!(c.len(), FAMILIES.len());
    assert!(c.contains(&("figuras".to_owned(), 2, 1, 1)));
    assert!(c.contains(&("itens".to_owned(), 1, 0, 0)));
    std::fs::remove_dir_all(root).unwrap();
}
