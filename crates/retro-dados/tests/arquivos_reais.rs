//! Testes contra os arquivos reais do jogo. Só rodam com a variável de ambiente apontando para a pasta;
//! sem ela, cada teste avisa e passa sem fazer nada. Nenhum dado real fica no repositório.
//!
//!   DOFUS_RETRO_CLIENTE  pasta do cliente (a que tem data/maps)
//!   DOFUS_RETRO_IDIOMA   pasta com versions_<língua>.txt e swf/ (padrão: <cliente>/data/lang)
//!   DOFUS_RETRO_SERVER_DATA      pasta scripts/data do servidor (maps/ e notloaded/), para conferir a decifração

use retro_dados::idioma::{ler_versoes, ArquivoDeIdioma};
use retro_dados::mapa::ArquivoDeMapa;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn pasta(var: &str) -> Option<PathBuf> {
    let p = std::env::var_os(var).map(PathBuf::from);
    if p.is_none() {
        eprintln!("{var} não definida: teste com arquivos reais pulado");
    }
    p
}

fn arquivos_de_mapa(cliente: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(cliente.join("data/maps"))
        .expect("data/maps")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "swf"))
        .collect();
    v.sort();
    v
}

#[test]
fn todos_os_mapas_abrem() {
    let Some(cliente) = pasta("DOFUS_RETRO_CLIENTE") else { return };
    let arquivos = arquivos_de_mapa(&cliente);
    assert!(!arquivos.is_empty());
    let mut falhas = Vec::new();
    for p in &arquivos {
        match ArquivoDeMapa::abrir(p) {
            Ok(m) => {
                let nome = p.file_name().unwrap().to_string_lossy();
                assert!(nome.starts_with(&format!("{}_", m.id)), "{nome}: id {}", m.id);
                assert!(m.dados_cifrados.len() % 2 == 0 && m.dados_cifrados.bytes().all(|b| b.is_ascii_hexdigit()));
            }
            Err(e) => falhas.push(format!("{}: {e}", p.display())),
        }
    }
    eprintln!("mapas lidos: {} de {}", arquivos.len() - falhas.len(), arquivos.len());
    assert!(falhas.is_empty(), "{:?}", &falhas[..falhas.len().min(10)]);
}

/// Lê as chaves de MapDef(id, "data", "chave", ...) nos roteiros Lua, sem regex.
fn chaves_lua(raiz: &Path) -> HashMap<(u32, String), String> {
    let mut out = HashMap::new();
    let mut pilha = vec![raiz.join("maps"), raiz.join("notloaded")];
    while let Some(d) = pilha.pop() {
        let Ok(it) = std::fs::read_dir(&d) else { continue };
        for e in it.flatten() {
            let p = e.path();
            if p.is_dir() {
                pilha.push(p);
            } else if p.extension().is_some_and(|x| x == "lua") {
                let Ok(t) = std::fs::read(&p) else { continue };
                let t = String::from_utf8_lossy(&t[..t.len().min(6000)]).into_owned();
                let Some(i) = t.find("MapDef(") else { continue };
                let campos: Vec<&str> = t[i + 7..].splitn(4, ',').map(|s| s.trim().trim_matches('"')).collect();
                if campos.len() == 4 {
                    if let Ok(id) = campos[0].parse() {
                        out.insert((id, campos[1].to_owned()), campos[2].to_owned());
                    }
                }
            }
        }
    }
    out
}

#[test]
fn mapas_decifram_com_as_chaves_do_servidor() {
    let (Some(cliente), Some(lua)) = (pasta("DOFUS_RETRO_CLIENTE"), pasta("DOFUS_RETRO_SERVER_DATA")) else { return };
    let chaves = chaves_lua(&lua);
    let (mut com_chave, mut ok, mut celulas) = (0, 0, 0usize);
    for p in arquivos_de_mapa(&cliente) {
        let nome = p.file_stem().unwrap().to_string_lossy().trim_end_matches('X').to_owned();
        let Some((id, data)) = nome.split_once('_') else { continue };
        let Some(chave) = chaves.get(&(id.parse().unwrap_or(0), data.to_owned())) else { continue };
        com_chave += 1;
        let m = ArquivoDeMapa::abrir(&p).unwrap();
        if let Ok(c) = m.celulas(chave) {
            ok += 1;
            celulas += c.len();
        }
    }
    eprintln!("mapas com chave no Lua: {com_chave}; decifrados: {ok}; células: {celulas}");
    assert!(com_chave > 0);
    assert!(ok * 100 >= com_chave * 99, "decifrou só {ok} de {com_chave}");
}

#[test]
fn idioma_mais_recente_abre() {
    let idioma = match std::env::var_os("DOFUS_RETRO_IDIOMA") {
        Some(p) => PathBuf::from(p),
        None => match pasta("DOFUS_RETRO_CLIENTE") {
            Some(c) => c.join("data/lang"),
            None => return,
        },
    };
    let Ok(texto) = std::fs::read_to_string(idioma.join("versions_pt.txt")) else {
        eprintln!("sem versions_pt.txt em {}: pulado", idioma.display());
        return;
    };
    let versoes = ler_versoes(&texto);
    assert!(versoes.len() > 30, "{} tipos", versoes.len());
    let mut abertos = 0;
    for v in &versoes {
        let caminho = idioma.join("swf").join(v.nome_do_arquivo());
        if !caminho.exists() {
            continue;
        }
        let a = ArquivoDeIdioma::abrir(&caminho).unwrap_or_else(|e| panic!("{}: {e}", caminho.display()));
        assert!(a.dados().count() > 0, "{} sem dados", v.nome_do_arquivo());
        abertos += 1;
    }
    eprintln!("arquivos de idioma abertos: {abertos} de {}", versoes.len());
    assert!(abertos > 30);
}
