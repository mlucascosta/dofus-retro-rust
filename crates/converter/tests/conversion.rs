//! Converters over a synthetic game folder (lang, maps and Lua scripts built here).

use retro_data::destination::{lang_from_json, PlainMap};
use retro_data::map::{self, Cell, CellFields};
use retro_data::swf::writer::{build_swf, variables_code, Literal as L};
use retro_data::swf::TAG_DO_ACTION;
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("retro-conversor-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn lang_becomes_json() {
    let root = folder("idioma");
    std::fs::create_dir_all(root.join("swf")).unwrap();
    std::fs::write(root.join("versions_xx.txt"), "&f=coisas,xx,3|faltando,xx,1").unwrap();
    let code = variables_code(&[("VERSION", L::Int(3)), ("C", L::Text("synthetic value".into()))]);
    std::fs::write(root.join("swf/coisas_xx_3.swf"), build_swf(6, true, &[(TAG_DO_ACTION, code)])).unwrap();
    let out = root.join("saida");
    let r = converter::convert_lang(&root, &out).unwrap();
    assert_eq!(r.converted, 1);
    assert_eq!(r.missing.len(), 1);
    let a = lang_from_json(&std::fs::read_to_string(out.join("idioma/coisas_xx.json")).unwrap()).unwrap();
    assert_eq!(a.get("C").and_then(|v| v.as_text()), Some("synthetic value"));
    std::fs::remove_dir_all(root).unwrap();
}

/// Extension of the server's map scripts (the input format, not a file name).
const SCRIPT_EXT: &str = "lua";

#[test]
fn maps_become_plain_text() {
    let root = folder("mapas");
    std::fs::create_dir_all(root.join("maps")).unwrap();
    std::fs::create_dir_all(root.join("lua/maps/regiao")).unwrap();
    let key = "4b2531243a7e";
    let plain: String = (0..32u16)
        .map(|i| Cell::build(&CellFields { active: true, movement: 4, ground: i, ..Default::default() }).text())
        .collect();
    for (id, with_key) in [(5u32, true), (6, false)] {
        let code = variables_code(&[
            ("id", L::Int(id as i32)),
            ("width", L::Int(5)),
            ("height", L::Int(4)),
            ("musicId", L::Int(2)),
            ("mapData", L::Text(map::encrypt(&plain, key).unwrap())),
        ]);
        std::fs::write(root.join(format!("maps/{id}_0101X.swf")), build_swf(6, true, &[(TAG_DO_ACTION, code)]))
            .unwrap();
        if with_key {
            let lua = format!("local map = MapDef(\n    {id},\n    \"0101\",\n    \"{key}\",\n    \"...\")\n");
            std::fs::write(root.join(format!("lua/maps/regiao/{id}_x.{SCRIPT_EXT}")), lua).unwrap();
        }
    }
    let out = root.join("saida");
    let r = converter::convert_maps(&root.join("maps"), &root.join("lua"), &out).unwrap();
    assert_eq!((r.converted, r.missing.len()), (1, 1));
    let m = PlainMap::read(&std::fs::read_to_string(out.join("mapas/5_0101.txt")).unwrap()).unwrap();
    assert_eq!((m.id, m.cells.len()), (5, 32));
    assert_eq!(m.fields.get("musicId").map(String::as_str), Some("2"));

    // what was missing comes ready from the decryption tool and is imported with a check
    let plain_dir = root.join("claros");
    std::fs::create_dir_all(&plain_dir).unwrap();
    std::fs::write(plain_dir.join("6_0101.txt"), format!("id = 6\nwidth = 5\nheight = 4\nmapData = {plain}\n"))
        .unwrap();
    std::fs::write(plain_dir.join("7_0101.txt"), "id = 7\nwidth = 5\nheight = 4\nmapData = ???\n").unwrap();
    let r = converter::import_plain_maps(&plain_dir, &out).unwrap();
    assert_eq!((r.converted, r.missing.len()), (1, 1));
    assert!(out.join("mapas/6_0101.txt").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn index_covers_every_swf_and_sound() {
    use retro_data::pack::{DataPack, ResourceKind, State};
    let root = folder("indice");
    let client = root.join("client");
    for rel in
        ["loader.swf", "data/maps/5_0101X.swf", "clips/sprites/10.swf", "clips/items/16/300.swf", "audio/musics.swf"]
    {
        let p = client.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"FWS").unwrap();
    }
    let pack = root.join("pack");
    std::fs::create_dir_all(pack.join("figuras/10")).unwrap();
    std::fs::write(pack.join("figuras/10/folha.json"), "{}").unwrap();
    std::fs::create_dir_all(pack.join("idioma")).unwrap();
    let audio = r#"{"formato":"idioma-1","variaveis":{"AUM":{"32":{"f":"m32.mp3","l":true,"v":90}},"AUE":{"7":{"f":"e7.mp3","l":false,"v":100}}}}"#;
    std::fs::write(pack.join("idioma/audio_xx.json"), audio).unwrap();
    let r = converter::build_index(&client, &pack, "xx").unwrap();
    let p = DataPack::open(&pack).unwrap();
    // 4 SWF (the audio one comes in through the sounds) + 1 lang + 2 sounds
    assert_eq!(p.resources.len(), 7, "{:?}", p.resources);
    assert_eq!(r.converted, 2);
    assert_eq!(p.resource("figura/10").unwrap().state, State::Converted);
    assert_eq!(p.resource("item/16/300").unwrap().path, "itens/16/300");
    assert_eq!(p.resource("item/16/300").unwrap().family, "itens");
    assert_eq!(p.resource("programa/loader").unwrap().kind, ResourceKind::Ui);
    assert_eq!(p.resource("programa/loader").unwrap().family, "programa");
    let m = p.resource("musica/32").unwrap();
    assert!(m.looped && m.volume == 90 && m.path == "sons/musicas/m32.mp3" && m.state == State::Pending);
    assert_eq!(p.resource("efeito_sonoro/7").unwrap().kind, ResourceKind::SoundEffect);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn destination_of_each_family() {
    let cases = [
        ("data/maps/5_0101X.swf", "mapa/5_0101", "mapas/5_0101.txt", "mapas"),
        ("clips/sprites/chevauchor/10.swf", "figura/chevauchor/10", "figuras/chevauchor/10", "figuras"),
        ("clips/items/16/300.swf", "item/16/300", "itens/16/300", "itens"),
        ("clips/spells/icons/3.swf", "feitico/icons/3", "feiticos/icons/3", "feiticos"),
        ("clips/artworks/big/7.swf", "ilustracao/big/7", "ilustracoes/big/7", "ilustracoes_big"),
        ("clips/artworks/faces/7.swf", "ilustracao/faces/7", "ilustracoes/faces/7", "ilustracoes_outras"),
        ("clips/gfx/g1.swf", "grafico_de_mapa/g1", "graficos-de-mapa/g1", "graficos_de_mapa"),
        ("clips/maps/3.swf", "grafico_de_mapa/fundos/3", "graficos-de-mapa/fundos/3", "graficos_de_mapa"),
        ("clips/ground.swf", "interface/clips/ground", "interface/clips/ground", "clips_soltos"),
        ("clips/emblems/up/1.swf", "interface/clips/emblems/up/1", "interface/clips/emblems/up/1", "emblemas"),
        ("clips/auras/1.swf", "interface/clips/auras/1", "interface/clips/auras/1", "icones"),
        ("clips/cinematics/2.swf", "interface/clips/cinematics/2", "interface/clips/cinematics/2", "cinematicas"),
        ("data/docs/de_1_2.swf", "documento/de_1_2", "documentos/de_1_2.json", "documentos"),
        ("data/docs/swf/25.swf", "interface/data/docs/swf/25", "interface/data/docs/swf/25", "documentos"),
        ("data/tutorials/1_7.swf", "tutorial/1_7", "tutoriais/1_7.json", "tutoriais"),
        ("modules/core.swf", "programa/core", "interface/programa/core", "programa"),
    ];
    for (rel, id, path, family) in cases {
        let d = converter::swf_destination(rel).unwrap();
        assert_eq!((d.id.as_str(), d.path.as_str(), d.family), (id, path, family), "{rel}");
        assert!(retro_data::pack::FAMILIES.contains(&d.family));
    }
    assert!(converter::swf_destination("audio/musics.swf").is_none());
    assert!(converter::swf_destination("data/lang/x.swf").is_none());
}

#[test]
fn docs_become_json_and_failures_enter_index() {
    use retro_data::swf::writer::{build_swf, Code};
    use retro_data::swf::TAG_DO_ACTION;
    let root = folder("documentos");
    let client = root.join("client");
    std::fs::create_dir_all(client.join("data/docs")).unwrap();
    std::fs::create_dir_all(client.join("data/tutorials")).unwrap();
    std::fs::create_dir_all(client.join("clips/items/1")).unwrap();
    let mut c = Code::new();
    c.text("this").read_variable().text("title").text("Carta inventada").write_member();
    std::fs::write(client.join("data/docs/xx_1_0.swf"), build_swf(6, false, &[(TAG_DO_ACTION, c.end())])).unwrap();
    let mut c = Code::new();
    c.text("this").read_variable().text("mapID").int(7).write_member();
    std::fs::write(client.join("data/tutorials/1_0.swf"), build_swf(6, false, &[(TAG_DO_ACTION, c.end())])).unwrap();
    std::fs::write(client.join("clips/items/1/2.swf"), b"FWS").unwrap();
    let pack = root.join("pack");
    let r = converter::convert_docs(&client, &pack).unwrap();
    assert_eq!((r.converted, r.missing.len()), (2, 0));
    let doc = std::fs::read_to_string(pack.join("documentos/xx_1_0.json")).unwrap();
    let doc = retro_data::destination::document_from_json(&doc).unwrap();
    assert_eq!(doc.variables["title"].as_text(), Some("Carta inventada"));
    // the decryption converter recorded a failure for the item
    std::fs::create_dir_all(pack.join("_conversao")).unwrap();
    std::fs::write(
        pack.join("_conversao/itens.jsonl"),
        "{\"id\": \"item/1/2\", \"estado\": \"falhou\", \"motivo\": \"no frames\"}\n",
    )
    .unwrap();
    converter::build_index(&client, &pack, "xx").unwrap();
    let p = retro_data::pack::DataPack::open(&pack).unwrap();
    assert_eq!(p.resource("tutorial/1_0").unwrap().state, retro_data::pack::State::Converted);
    assert_eq!(p.resource("item/1/2").unwrap().state, retro_data::pack::State::Failed("no frames".into()));
    let table = converter::completeness_table(&pack).unwrap();
    assert!(table.lines().any(|l| l.starts_with("documentos") && l.contains(" 1 ")), "{table}");
    assert!(table.lines().any(|l| l.starts_with("itens") && l.contains(" 1 ")), "{table}");
    std::fs::remove_dir_all(root).unwrap();
}
