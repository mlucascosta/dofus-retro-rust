//! Target formats with synthetic data: lang as JSON, plain map, converted sprite.

use retro_data::destination::{lang_from_json, lang_to_json, png_size, PlainMap, Sheet};
use retro_data::lang::LangFile;
use retro_data::map::{Cell, CellFields};
use retro_data::{AvmValue, DataError};
use std::collections::BTreeMap;

#[test]
fn lang_round_trip_in_json() {
    let mut item = BTreeMap::new();
    item.insert("n".to_owned(), AvmValue::Text("Nome sintético".into()));
    item.insert("l".to_owned(), AvmValue::List(vec![AvmValue::Int(1), AvmValue::Number(2.5), AvmValue::Bool(false)]));
    let mut q = BTreeMap::new();
    q.insert("7".to_owned(), AvmValue::Object(item));
    let mut variables = BTreeMap::new();
    variables.insert("Q".to_owned(), AvmValue::Object(q));
    variables.insert("VERSION".to_owned(), AvmValue::Int(3));
    let a = LangFile { variables };
    let json = lang_to_json(&a);
    assert_eq!(lang_from_json(&json).unwrap(), a);
    assert!(lang_from_json("{\"variaveis\":{}}").is_err());
}

#[test]
fn plain_map_round_trip() {
    let cells: Vec<Cell> = (0..32u16)
        .map(|i| Cell::build(&CellFields { active: true, movement: 4, ground: i * 3, ..Default::default() }))
        .collect();
    let mut fields = BTreeMap::new();
    fields.insert("bOutdoor".to_owned(), "true".to_owned());
    let m = PlainMap { id: 9, width: 5, height: 4, fields, cells };
    let text = m.write();
    assert!(text.starts_with("id = 9\nwidth = 5\nheight = 4\n"));
    assert_eq!(PlainMap::read(&text).unwrap(), m);
    assert!(matches!(PlainMap::read("id = 1\nwidth = 2\n"), Err(DataError::MissingField("height"))));
}

/// Only the start of a PNG (signature and header): it is what the metadata reader needs.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    v.extend_from_slice(&width.to_be_bytes());
    v.extend_from_slice(&height.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    v
}

const SHEET: &str = r#"{"figura": "sintetica.swf", "zoom": 2, "quadros_por_segundo": 24,
 "casas_de_cor": {"1": 3, "2": 1},
 "chaves_da_mascara": {"1": [255, 0, 0], "2": [0, 255, 0], "3": [0, 0, 255]},
 "animacoes": [
  {"nome": "walkR", "acao": "walk", "direcao": "R", "quadros": 3, "largura": 10, "altura": 20,
   "ancora": [5.0, 18.5], "ancora_conferida_pelo_tamanho": true, "posicoes": [[0, 0], [10, 0], [20, 0]]},
  {"nome": "staticS", "acao": "static", "direcao": "S", "quadros": 1, "largura": 8, "altura": 20,
   "ancora": null, "ancora_conferida_pelo_tamanho": false, "posicoes": [[0, 20]]}]}"#;

#[test]
fn sprite_sheet() {
    let folder = std::env::temp_dir().join(format!("retro-folha-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("folha.json"), SHEET).unwrap();
    std::fs::write(folder.join("base.png"), png(30, 40)).unwrap();
    std::fs::write(folder.join("mascara.png"), png(30, 40)).unwrap();
    let f = Sheet::open(&folder).unwrap();
    assert_eq!((f.zoom, f.sheet_size, f.animations.len()), (2, (30, 40), 2));
    let walk = f.animation("walkR").unwrap();
    assert_eq!(walk.frame(2).unwrap().x, 20);
    assert_eq!(walk.anchor, Some((5.0, 18.5)));
    assert_eq!(f.animation("staticS").unwrap().anchor, None);
    assert_eq!(f.color_slots.get(&1), Some(&3));
    assert_eq!(f.point_slot([250, 10, 5, 255]), Some(1));
    assert_eq!(f.point_slot([0, 0, 250, 255]), Some(3));
    assert_eq!(f.point_slot([250, 10, 5, 0]), None);
    assert_eq!(f.point_slot([128, 128, 128, 255]), None);
    // a mask of another size and a frame outside the sheet are errors
    std::fs::write(folder.join("mascara.png"), png(30, 39)).unwrap();
    assert!(Sheet::open(&folder).is_err());
    assert!(Sheet::read_metadata(SHEET, (29, 40)).is_err());
    std::fs::remove_dir_all(folder).unwrap();
    assert!(png_size(b"GIF89a").is_err());
}
