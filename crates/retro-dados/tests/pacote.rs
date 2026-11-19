//! Índice do pacote de dados com uma pasta sintética.

use retro_dados::pacote::{Estado, Pacote, TipoDeRecurso};

const INDICE: &str = r#"{"formato": "pacote-1", "versao_do_jogo": "1.39.8", "gerado_em": "2026-11-19",
 "recursos": [
  {"id": "figura/1", "tipo": "figura", "caminho": "figuras/1", "origem": "clips/sprites/1.swf", "estado": "convertido"},
  {"id": "musica/2", "tipo": "musica", "caminho": "sons/musicas/2.mp3", "origem": "audio/musics.swf",
   "estado": "convertido", "laco": true, "volume": 80},
  {"id": "feitico/3", "tipo": "feitico", "caminho": "feiticos/3", "origem": "clips/spells/3.swf", "estado": "pendente"},
  {"id": "mapa/4", "tipo": "mapa", "caminho": "mapas/4_0101.txt", "origem": "data/maps/4_0101X.swf", "estado": "convertido"}
 ]}"#;

#[test]
fn indice_do_pacote() {
    let raiz = std::env::temp_dir().join(format!("retro-pacote-{}", std::process::id()));
    std::fs::create_dir_all(raiz.join("figuras/1")).unwrap();
    std::fs::create_dir_all(raiz.join("sons/musicas")).unwrap();
    std::fs::write(raiz.join("sons/musicas/2.mp3"), b"sintetico").unwrap();
    std::fs::write(raiz.join("pacote.json"), INDICE).unwrap();
    let p = Pacote::abrir(&raiz).unwrap();
    assert_eq!((p.versao_do_jogo.as_str(), p.recursos.len()), ("1.39.8", 4));
    let m = p.recurso("musica/2").unwrap();
    assert!(m.tipo.eh_som() && m.laco);
    assert_eq!(m.volume, 80);
    assert_eq!(p.caminho_de("figura/1"), Some(raiz.join("figuras/1")));
    assert_eq!(p.caminho_de("feitico/3"), None);
    assert_eq!(p.pendentes().map(|r| r.tipo).collect::<Vec<_>>(), [TipoDeRecurso::Feitico]);
    // o mapa está marcado como convertido mas não existe na pasta
    assert_eq!(p.conferir().iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["mapa/4"]);
    assert_eq!(p.recurso("mapa/4").unwrap().estado, Estado::Convertido);
    std::fs::remove_dir_all(raiz).unwrap();
}

#[test]
fn indice_invalido() {
    let r = std::path::Path::new("/nao/existe");
    assert!(Pacote::ler_indice(r, r#"{"formato": "outro", "recursos": []}"#).is_err());
    let fora = r#"{"formato": "pacote-1", "recursos": [{"id": "x", "tipo": "item", "caminho": "../fora.png"}]}"#;
    assert!(Pacote::ler_indice(r, fora).is_err());
    let rep = r#"{"formato": "pacote-1", "recursos": [{"id": "x", "caminho": "a"}, {"id": "x", "caminho": "b"}]}"#;
    assert!(Pacote::ler_indice(r, rep).is_err());
}
