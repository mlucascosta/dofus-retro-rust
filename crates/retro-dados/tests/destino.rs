//! Formatos de destino com dados sintéticos: idioma em JSON, mapa claro, figura convertida.

use retro_dados::destino::{idioma_de_json, idioma_para_json, tamanho_png, Folha, MapaClaro};
use retro_dados::idioma::ArquivoDeIdioma;
use retro_dados::mapa::{CamposDaCelula, Celula};
use retro_dados::{ErroDeDados, Valor};
use std::collections::BTreeMap;

#[test]
fn idioma_ida_e_volta_em_json() {
    let mut item = BTreeMap::new();
    item.insert("n".to_owned(), Valor::Texto("Nome sintético".into()));
    item.insert("l".to_owned(), Valor::Lista(vec![Valor::Inteiro(1), Valor::Numero(2.5), Valor::Booleano(false)]));
    let mut q = BTreeMap::new();
    q.insert("7".to_owned(), Valor::Objeto(item));
    let mut variaveis = BTreeMap::new();
    variaveis.insert("Q".to_owned(), Valor::Objeto(q));
    variaveis.insert("VERSION".to_owned(), Valor::Inteiro(3));
    let a = ArquivoDeIdioma { variaveis };
    let json = idioma_para_json(&a);
    assert_eq!(idioma_de_json(&json).unwrap(), a);
    assert!(idioma_de_json("{\"variaveis\":{}}").is_err());
}

#[test]
fn mapa_claro_ida_e_volta() {
    let celulas: Vec<Celula> = (0..32u16)
        .map(|i| Celula::montar(&CamposDaCelula { ativa: true, movimento: 4, chao: i * 3, ..Default::default() }))
        .collect();
    let mut campos = BTreeMap::new();
    campos.insert("bOutdoor".to_owned(), "true".to_owned());
    let m = MapaClaro { id: 9, largura: 5, altura: 4, campos, celulas };
    let texto = m.escrever();
    assert!(texto.starts_with("id = 9\nwidth = 5\nheight = 4\n"));
    assert_eq!(MapaClaro::ler(&texto).unwrap(), m);
    assert!(matches!(MapaClaro::ler("id = 1\nwidth = 2\n"), Err(ErroDeDados::CampoAusente("height"))));
}

/// Só o começo de um PNG (assinatura e cabeçalho): é o que o leitor de metadados precisa.
fn png(largura: u32, altura: u32) -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    v.extend_from_slice(&largura.to_be_bytes());
    v.extend_from_slice(&altura.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    v
}

const FOLHA: &str = r#"{"figura": "sintetica.swf", "zoom": 2, "quadros_por_segundo": 24,
 "casas_de_cor": {"1": 3, "2": 1},
 "chaves_da_mascara": {"1": [255, 0, 0], "2": [0, 255, 0], "3": [0, 0, 255]},
 "animacoes": [
  {"nome": "walkR", "acao": "walk", "direcao": "R", "quadros": 3, "largura": 10, "altura": 20,
   "ancora": [5.0, 18.5], "ancora_conferida_pelo_tamanho": true, "posicoes": [[0, 0], [10, 0], [20, 0]]},
  {"nome": "staticS", "acao": "static", "direcao": "S", "quadros": 1, "largura": 8, "altura": 20,
   "ancora": null, "ancora_conferida_pelo_tamanho": false, "posicoes": [[0, 20]]}]}"#;

#[test]
fn folha_de_figura() {
    let pasta = std::env::temp_dir().join(format!("retro-folha-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::write(pasta.join("folha.json"), FOLHA).unwrap();
    std::fs::write(pasta.join("base.png"), png(30, 40)).unwrap();
    std::fs::write(pasta.join("mascara.png"), png(30, 40)).unwrap();
    let f = Folha::abrir(&pasta).unwrap();
    assert_eq!((f.zoom, f.tamanho_da_folha, f.animacoes.len()), (2, (30, 40), 2));
    let walk = f.animacao("walkR").unwrap();
    assert_eq!(walk.quadro(2).unwrap().x, 20);
    assert_eq!(walk.ancora, Some((5.0, 18.5)));
    assert_eq!(f.animacao("staticS").unwrap().ancora, None);
    assert_eq!(f.casas_de_cor.get(&1), Some(&3));
    assert_eq!(f.casa_do_ponto([250, 10, 5, 255]), Some(1));
    assert_eq!(f.casa_do_ponto([0, 0, 250, 255]), Some(3));
    assert_eq!(f.casa_do_ponto([250, 10, 5, 0]), None);
    assert_eq!(f.casa_do_ponto([128, 128, 128, 255]), None);
    // máscara de outro tamanho e quadro fora da folha são erros
    std::fs::write(pasta.join("mascara.png"), png(30, 39)).unwrap();
    assert!(Folha::abrir(&pasta).is_err());
    assert!(Folha::ler_metadados(FOLHA, (29, 40)).is_err());
    std::fs::remove_dir_all(pasta).unwrap();
    assert!(tamanho_png(b"GIF89a").is_err());
}
