//! Data pack index with a synthetic folder.

use retro_data::pack::{DataPack, ResourceKind, State};

const INDEX: &str = r#"{"formato": "pacote-1", "versao_do_jogo": "1.39.8", "gerado_em": "2026-11-19",
 "recursos": [
  {"id": "figura/1", "tipo": "figura", "caminho": "figuras/1", "origem": "clips/sprites/1.swf", "estado": "convertido"},
  {"id": "musica/2", "tipo": "musica", "caminho": "sons/musicas/2.mp3", "origem": "audio/musics.swf",
   "estado": "convertido", "laco": true, "volume": 80},
  {"id": "feitico/3", "tipo": "feitico", "caminho": "feiticos/3", "origem": "clips/spells/3.swf", "estado": "pendente"},
  {"id": "mapa/4", "tipo": "mapa", "caminho": "mapas/4_0101.txt", "origem": "data/maps/4_0101X.swf", "estado": "convertido"}
 ]}"#;

#[test]
fn pack_index() {
    let root = std::env::temp_dir().join(format!("retro-pacote-{}", std::process::id()));
    std::fs::create_dir_all(root.join("figuras/1")).unwrap();
    std::fs::create_dir_all(root.join("sons/musicas")).unwrap();
    std::fs::write(root.join("sons/musicas/2.mp3"), b"synthetic").unwrap();
    std::fs::write(root.join("pacote.json"), INDEX).unwrap();
    let p = DataPack::open(&root).unwrap();
    assert_eq!((p.game_version.as_str(), p.resources.len()), ("1.39.8", 4));
    let m = p.resource("musica/2").unwrap();
    assert!(m.kind.is_sound() && m.looped);
    assert_eq!(m.volume, 80);
    assert_eq!(p.path_of("figura/1"), Some(root.join("figuras/1")));
    assert_eq!(p.path_of("feitico/3"), None);
    assert_eq!(p.pending().map(|r| r.kind).collect::<Vec<_>>(), [ResourceKind::Spell]);
    // the map is marked as converted but does not exist in the folder
    assert_eq!(p.check().iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["mapa/4"]);
    assert_eq!(p.resource("mapa/4").unwrap().state, State::Converted);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_index() {
    let r = std::path::Path::new("/nao/existe");
    assert!(DataPack::read_index(r, r#"{"formato": "other", "recursos": []}"#).is_err());
    let outside = r#"{"formato": "pacote-1", "recursos": [{"id": "x", "tipo": "item", "caminho": "../fora.png"}]}"#;
    assert!(DataPack::read_index(r, outside).is_err());
    let rep = r#"{"formato": "pacote-1", "recursos": [{"id": "x", "caminho": "a"}, {"id": "x", "caminho": "b"}]}"#;
    assert!(DataPack::read_index(r, rep).is_err());
}
