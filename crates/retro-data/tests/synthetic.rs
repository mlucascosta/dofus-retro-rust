//! Tests with synthetic files generated right here (nothing from the game).

use retro_data::avm1::{file_variables, Vm};
use retro_data::lang::{read_versions, LangFile};
use retro_data::map::{self, Cell, CellFields, MapFile};
use retro_data::swf::writer::{build_swf, variables_code, Code, Literal as L};
use retro_data::swf::{SwfFile, TAG_DO_ACTION};
use retro_data::{AvmValue, DataError};

#[test]
fn swf_round_trip_with_and_without_compression() {
    let large = vec![7u8; 300];
    for compress in [false, true] {
        let b = build_swf(6, compress, &[(9, vec![1, 2, 3]), (TAG_DO_ACTION, large.clone())]);
        let a = SwfFile::read(&b).unwrap();
        assert_eq!(a.version, 6);
        assert_eq!(a.compressed, compress);
        let tags: Vec<_> = a.tags().map(Result::unwrap).collect();
        assert_eq!(tags.len(), 3);
        assert_eq!((tags[0].kind, tags[0].data), (9, &[1u8, 2, 3][..]));
        assert_eq!((tags[1].kind, tags[1].data.len()), (TAG_DO_ACTION, 300));
        assert_eq!(tags[2].kind, 0);
    }
}

#[test]
fn invalid_swf() {
    assert!(matches!(SwfFile::read(b"PNG\x01\x02\x03\x04\x05\x06"), Err(DataError::NotSwf)));
    assert!(matches!(SwfFile::read(b"ZWS\x0d\0\0\0\0\0"), Err(DataError::UnsupportedCompression)));
    let mut b = build_swf(6, false, &[(TAG_DO_ACTION, vec![0; 100])]);
    b.truncate(b.len() - 50);
    let a = SwfFile::read(&b).unwrap();
    assert!(a.tags().any(|r| r.is_err()));
}

#[test]
fn code_with_constants_objects_and_lists() {
    // T = new Object(); T[5] = {n: "Nome " + "cinco", l: [1, 2.5, true]}; T["x"] = null; V = 3
    let mut c = Code::new();
    c.constants(&["T", "n", "l"]);
    c.push_value(&[L::Constant(0), L::Int(0), L::Text("Object".into())]).new_object().write_variable();
    c.push_value(&[L::Constant(0)]).read_variable();
    c.int(5);
    c.push_value(&[L::Constant(1), L::Text("Nome ".into()), L::Text("cinco".into())]).add();
    c.push_value(&[L::Constant(2), L::Bool(true), L::Number(2.5), L::Int(1), L::Int(3)]).build_list();
    c.int(2).build_object().write_member();
    c.push_value(&[L::Constant(0)]).read_variable().text("x").push_value(&[L::Null]).write_member();
    c.text("V").int(3).write_variable();
    let mut m = Vm::new();
    m.run(&c.end()).unwrap();
    let v = m.variables();
    let t = &v["T"];
    let five = t.field("5").unwrap();
    assert_eq!(five.field("n"), Some(&AvmValue::Text("Nome cinco".into())));
    assert_eq!(
        five.field("l").and_then(AvmValue::as_list),
        Some(&[AvmValue::Int(1), AvmValue::Number(2.5), AvmValue::Bool(true)][..])
    );
    assert_eq!(t.field("x"), Some(&AvmValue::Null));
    assert_eq!(v["V"], AvmValue::Int(3));
}

#[test]
fn method_call_keeps_stack_balanced() {
    // System.security.allowDomain("x"); A = 1
    let mut c = Code::new();
    c.text("x").int(1).text("System").read_variable().text("security").read_member().text("allowDomain");
    c.0.push(0x52);
    c.discard();
    c.text("A").int(1).write_variable();
    let mut m = Vm::new();
    m.run(&c.end()).unwrap();
    assert_eq!(m.variables()["A"], AvmValue::Int(1));
}

#[test]
fn unsupported_instruction_is_error() {
    let mut c = Code::new();
    c.int(1);
    c.0.extend_from_slice(&[0x99, 2, 0, 0, 0]); // jump
    assert!(matches!(Vm::new().run(&c.end()), Err(DataError::UnsupportedInstruction(0x99))));
}

fn synthetic_lang() -> Vec<u8> {
    let mut c = Code::new();
    c.text("VERSION").int(42).write_variable();
    c.text("FILE_BEGIN").push_value(&[L::Bool(true)]).write_variable();
    c.text("Q").int(0).text("Object").new_object().write_variable();
    for (id, name) in [(1, "Primeira"), (2, "Segunda")] {
        c.text("Q").read_variable().int(id);
        c.text("n").text(name).text("v").int(id * 10).int(2).build_object().write_member();
    }
    c.text("FILE_END").push_value(&[L::Bool(true)]).write_variable();
    build_swf(6, true, &[(TAG_DO_ACTION, c.end())])
}

#[test]
fn lang_file() {
    let a = LangFile::read(&synthetic_lang()).unwrap();
    assert_eq!(a.version(), Some(42));
    let data: Vec<_> = a.data().map(|(k, _)| k.as_str()).collect();
    assert_eq!(data, ["Q"]);
    let q = a.get("Q").unwrap().as_object().unwrap();
    assert_eq!(q.len(), 2);
    assert_eq!(q["2"].field("n"), Some(&AvmValue::Text("Segunda".into())));
    assert_eq!(q["2"].field("v").and_then(AvmValue::as_int), Some(20));
}

#[test]
fn version_list() {
    let v = read_versions("&f=items,pt,1169|classes,pt,1166|quebrado|maps,pt,x\n");
    assert_eq!(v.len(), 2);
    assert_eq!(v[1].file_name(), "classes_pt_1166.swf");
}

/// Synthetic key in hexadecimal; contains "%41" to exercise the key unescaping.
const KEY: &str = "4b2531243a7e254137716c5a7a2f5d4c2d2b";

fn synthetic_cells(n: usize) -> Vec<CellFields> {
    (0..n)
        .map(|i| CellFields {
            active: i % 7 != 0,
            line_of_sight: i % 3 != 0,
            movement: if i % 5 == 0 { 0 } else { 4 },
            height: (7 + i % 3) as u8,
            slope: (i % 2) as u8,
            ground: (i * 37 % 2048) as u16,
            object1: (i * 101 % 16384) as u16,
            object2: (i * 13 % 16384) as u16,
            interactive: i % 11 == 0,
        })
        .collect()
}

#[test]
fn cell_round_trip() {
    for c in synthetic_cells(500) {
        let cell = Cell::build(&c);
        assert_eq!(cell.fields(), c);
        assert_eq!(Cell::from_text(cell.text().as_bytes()).unwrap(), cell);
    }
}

#[test]
fn decrypt_and_encrypt() {
    let plain: String = synthetic_cells(40).iter().map(|c| Cell::build(c).text()).collect();
    let enc = map::encrypt(&plain, KEY).unwrap();
    assert!(enc.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_ne!(enc, plain);
    assert_eq!(map::decrypt(&enc, KEY).unwrap(), plain);
    // a key with an odd number of digits is also accepted
    let enc2 = map::encrypt(&plain, "abc").unwrap();
    assert_eq!(map::decrypt(&enc2, "abc").unwrap(), plain);
    // wrong key: a character outside the alphabet shows up
    assert!(matches!(map::decrypt(&enc, "00112233"), Err(DataError::OutOfAlphabet { .. })));
    assert!(matches!(map::decrypt("zz", KEY), Err(DataError::NotHex(0))));
}

fn synthetic_map(width: u32, height: u32) -> (Vec<u8>, Vec<CellFields>) {
    let n = (width * height + (width - 1) * (height - 1)) as usize;
    let fields = synthetic_cells(n);
    let plain: String = fields.iter().map(|c| Cell::build(c).text()).collect();
    let code = variables_code(&[
        ("id", L::Int(777)),
        ("width", L::Int(width as i32)),
        ("height", L::Int(height as i32)),
        ("backgroundNum", L::Int(12)),
        ("ambianceId", L::Int(0)),
        ("musicId", L::Int(3)),
        ("bOutdoor", L::Bool(true)),
        ("capabilities", L::Int(98)),
        ("mapData", L::Text(map::encrypt(&plain, KEY).unwrap())),
        ("canAggro", L::Bool(true)),
    ]);
    (build_swf(6, true, &[(9, vec![0, 0, 0]), (TAG_DO_ACTION, code)]), fields)
}

#[test]
fn full_map_file() {
    let (bytes, fields) = synthetic_map(15, 17);
    let m = MapFile::read(&bytes).unwrap();
    assert_eq!((m.id, m.width, m.height, m.background, m.music, m.capabilities), (777, 15, 17, 12, 3, 98));
    assert!(m.outdoor);
    assert_eq!(m.variables.get("canAggro"), Some(&AvmValue::Bool(true)));
    let cells = m.cells(KEY).unwrap();
    assert_eq!(cells.len() as u32, m.expected_cells());
    assert_eq!(cells.len(), 479);
    assert!(cells.iter().zip(&fields).all(|(c, e)| c.fields() == *e));
    let walkable = cells.iter().filter(|c| c.walkable()).count();
    assert_eq!(walkable, fields.iter().filter(|c| c.active && c.movement > 0).count());
}

#[test]
fn map_without_data_is_error() {
    let b = build_swf(6, false, &[(TAG_DO_ACTION, variables_code(&[("id", L::Int(1))]))]);
    assert!(matches!(MapFile::read(&b), Err(DataError::MissingField("width"))));
    let swf = SwfFile::read(&b).unwrap();
    assert_eq!(file_variables(&swf).unwrap()["id"], AvmValue::Int(1));
}

#[test]
fn screen_positions() {
    // width 15: row 0 has 15 cells, row 1 has 14 shifted half a cell
    assert_eq!(map::screen_position(0, 15, 7), (0.0, 0.0));
    assert_eq!(map::screen_position(14, 15, 7), (14.0 * 53.0, 0.0));
    assert_eq!(map::screen_position(15, 15, 7), (26.5, 13.5));
    assert_eq!(map::screen_position(29, 15, 7), (2.0 * 13.5 * 0.0, 27.0));
    assert_eq!(map::screen_position(29, 15, 8), (0.0, 7.0));
}
