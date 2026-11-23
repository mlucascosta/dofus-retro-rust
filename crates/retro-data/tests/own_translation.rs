//! Our own translation over the lang (`ESPECIFICACOES/02-idioma.md` §9): a file in the data pack replaces names of
//! items, item kinds and jobs; ids the lang does not have are left out.

use retro_data::typed_lang::{GameLang, Item};
use serde_json::json;

#[test]
fn own_names_go_over_the_lang_ones() {
    let mut g = GameLang::default();
    g.items
        .items
        .insert(7, Item { id: 7, name: "Lã de Bicho".into(), kind: 1, gfx: 1, level: 1, description: String::new() });
    g.items.kinds.insert(9, "Ring".into());
    g.jobs.insert(2, "Lumberjack".into());
    g.monsters.monsters.insert(
        3,
        retro_data::typed_lang::Monster {
            id: 3,
            name: "Gobball".into(),
            sprite: 1,
            race: 1,
            alignment: -1,
            undeciphered_flags: [false; 3],
            grades: vec![],
        },
    );
    let n = g.apply_translation(&json!({
        "formato": "traducao-1",
        "itens": {"7": "Lã de Carneirinho", "99": "não existe"},
        "tipos": {"9": "Anel"},
        "profissoes": {"2": "Lenhador"},
        "monstros": {"3": "Papatudo"}
    }));
    assert_eq!(n, 4);
    assert_eq!(g.monsters.monsters[&3].name, "Papatudo");
    assert_eq!(g.items.items[&7].name, "Lã de Carneirinho");
    assert_eq!(g.items.kinds[&9], "Anel");
    assert_eq!(g.jobs[&2], "Lenhador");
    assert!(!g.items.items.contains_key(&99));
}

#[test]
fn the_file_in_the_pack_is_read_when_present() {
    let p = std::env::temp_dir().join(format!("retro-traducao-{}", std::process::id()));
    std::fs::create_dir_all(p.join("idioma")).unwrap();
    // no lang files at all: the translation has nothing to change, and opening still works
    std::fs::write(p.join("idioma/traducao_pt.json"), r#"{"itens": {"1": "x"}}"#).unwrap();
    let g = GameLang::open(&p, "pt").unwrap();
    assert!(g.items.items.is_empty());
    std::fs::write(p.join("idioma/traducao_pt.json"), "não é json").unwrap();
    assert!(GameLang::open(&p, "pt").is_err());
    let _ = std::fs::remove_dir_all(&p);
}
