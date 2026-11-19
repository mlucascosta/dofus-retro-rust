//! Conversores de SWF para os formatos de destino (`retro_dados::destino`). Rodam na máquina do autor, lendo a
//! pasta do jogo original, e gravam numa pasta de dados fora do repositório.

use retro_dados::destino::{idioma_para_json, MapaClaro};
use retro_dados::idioma::{ler_versoes, ArquivoDeIdioma};
use retro_dados::mapa::ArquivoDeMapa;
use retro_dados::ErroDeDados;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Resumo {
    pub convertidos: usize,
    pub faltaram: Vec<String>,
}

/// Idioma: para cada `versions_<língua>.txt`, converte a versão vigente de cada tipo em
/// `<saída>/idioma/<tipo>_<língua>.json`.
pub fn converter_idioma(pasta: &Path, saida: &Path) -> Result<Resumo, ErroDeDados> {
    let destino = saida.join("idioma");
    std::fs::create_dir_all(&destino)?;
    let mut r = Resumo::default();
    let mut versoes: Vec<_> = std::fs::read_dir(pasta)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("versions_")))
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    versoes.sort();
    for v in versoes {
        for item in ler_versoes(&std::fs::read_to_string(&v)?) {
            let origem = pasta.join("swf").join(item.nome_do_arquivo());
            match ArquivoDeIdioma::abrir(&origem) {
                Ok(a) => {
                    std::fs::write(destino.join(format!("{}_{}.json", item.tipo, item.lingua)), idioma_para_json(&a))?;
                    r.convertidos += 1;
                }
                Err(e) => r.faltaram.push(format!("{}: {e}", item.nome_do_arquivo())),
            }
        }
    }
    Ok(r)
}

/// Chaves dos mapas nos roteiros Lua do servidor (`MapDef(id, "data", "chave", ...)`), por (id, data).
pub fn chaves_lua(raiz: &Path) -> HashMap<(u32, String), String> {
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
                let c: Vec<&str> = t[i + 7..].splitn(4, ',').map(|s| s.trim().trim_matches('"')).collect();
                if let (4, Ok(id)) = (c.len(), c[0].parse()) {
                    out.insert((id, c[1].to_owned()), c[2].to_owned());
                }
            }
        }
    }
    out
}

/// Mapas: decifra cada `<id>_<data>X.swf` com a chave do servidor e grava `<saída>/mapas/<id>_<data>.txt`.
/// Mapas sem chave (ou com chave errada) ficam em `faltaram`; para eles, use a recuperação estatística da ferramentas externas
/// e traga o resultado com [`importar_mapas_claros`].
pub fn converter_mapas(pasta_mapas: &Path, lua: &Path, saida: &Path) -> Result<Resumo, ErroDeDados> {
    let destino = saida.join("mapas");
    std::fs::create_dir_all(&destino)?;
    let chaves = chaves_lua(lua);
    let mut r = Resumo::default();
    let mut arquivos: Vec<_> = std::fs::read_dir(pasta_mapas)?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    arquivos.sort();
    for p in arquivos.into_iter().filter(|p| p.extension().is_some_and(|x| x == "swf")) {
        let nome = p.file_stem().unwrap_or_default().to_string_lossy().trim_end_matches('X').to_owned();
        let Some((id, data)) = nome.split_once('_') else { continue };
        let convertido = chaves
            .get(&(id.parse().unwrap_or(0), data.to_owned()))
            .ok_or(ErroDeDados::ChaveVazia)
            .and_then(|k| MapaClaro::de_arquivo(&ArquivoDeMapa::abrir(&p)?, k));
        match convertido {
            Ok(m) => {
                std::fs::write(destino.join(format!("{nome}.txt")), m.escrever())?;
                r.convertidos += 1;
            }
            Err(e) => r.faltaram.push(format!("{nome}: {e}")),
        }
    }
    Ok(r)
}

/// Traz mapas já claros (por exemplo, de `mapas-decifrados/` da ferramentas externas), conferindo cada um.
pub fn importar_mapas_claros(pasta: &Path, saida: &Path) -> Result<Resumo, ErroDeDados> {
    let destino = saida.join("mapas");
    std::fs::create_dir_all(&destino)?;
    let mut r = Resumo::default();
    for e in std::fs::read_dir(pasta)?.flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "txt")
            || p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('_'))
        {
            continue;
        }
        let alvo = destino.join(p.file_name().unwrap_or_default());
        if alvo.exists() {
            continue;
        }
        match std::fs::read(&p)
            .map_err(ErroDeDados::from)
            .and_then(|b| MapaClaro::ler(&b.iter().map(|&c| char::from(c)).collect::<String>()))
        {
            Ok(m) => {
                std::fs::write(alvo, m.escrever())?;
                r.convertidos += 1;
            }
            Err(e) => r.faltaram.push(format!("{}: {e}", p.display())),
        }
    }
    Ok(r)
}

/// Onde cada arquivo do cliente vai parar no pacote: (id, tipo, caminho no pacote).
pub fn destino_do_swf(rel: &str) -> Option<(String, &'static str, String)> {
    let sem = rel.strip_suffix(".swf")?;
    let p: Vec<&str> = sem.split('/').collect();
    Some(match p.as_slice() {
        ["data", "maps", nome] => {
            let n = nome.trim_end_matches('X');
            (format!("mapa/{n}"), "mapa", format!("mapas/{n}.txt"))
        }
        ["data", "lang", ..] => return None, // o idioma entra pelos JSON convertidos
        ["clips", "sprites", resto @ ..] => {
            let r = resto.join("/");
            (format!("figura/{r}"), "figura", format!("figuras/{r}"))
        }
        ["clips", "artworks", resto @ ..] => {
            let r = resto.join("/");
            (format!("ilustracao/{r}"), "ilustracao", format!("ilustracoes/{r}.png"))
        }
        ["clips", "items", resto @ ..] => {
            let r = resto.join("/");
            (format!("item/{r}"), "item", format!("itens/{r}.png"))
        }
        ["clips", "spells", resto @ ..] => {
            let r = resto.join("/");
            (format!("feitico/{r}"), "feitico", format!("feiticos/{r}"))
        }
        ["clips", "gfx", n] => (format!("grafico_de_mapa/{n}"), "grafico_de_mapa", format!("graficos-de-mapa/{n}")),
        ["audio", _] => return None, // os sons entram pelo índice do idioma `audio`
        _ => (format!("interface/{sem}"), "interface", format!("interface/{sem}")),
    })
}

fn entrada(pacote: &Path, id: &str, tipo: &str, caminho: &str, origem: &str, extra: &str) -> String {
    let estado = if pacote.join(caminho).exists() { "convertido" } else { "pendente" };
    let q = |s: &str| retro_dados::destino::valor_para_json(&retro_dados::Valor::Texto(s.to_owned())).to_string();
    format!(
        "  {{\"id\": {}, \"tipo\": {}, \"caminho\": {}, \"origem\": {}, \"estado\": \"{estado}\"{extra}}}",
        q(id),
        q(tipo),
        q(caminho),
        q(origem)
    )
}

/// Gera `pacote.json`: uma entrada para cada SWF do cliente e para cada som do idioma `audio`
/// (`<pacote>/idioma/audio_<língua>.json`), marcada como convertida se o destino já existe no pacote.
pub fn gerar_indice(cliente: &Path, pacote: &Path, lingua: &str) -> Result<Resumo, ErroDeDados> {
    let mut linhas = Vec::new();
    let mut pilha = vec![cliente.to_owned()];
    let mut arquivos = Vec::new();
    while let Some(d) = pilha.pop() {
        for e in std::fs::read_dir(&d)?.flatten() {
            let p = e.path();
            if p.is_dir() {
                pilha.push(p);
            } else if p.extension().is_some_and(|x| x == "swf") {
                arquivos.push(p.strip_prefix(cliente).unwrap_or(&p).to_string_lossy().replace('\\', "/"));
            }
        }
    }
    arquivos.sort();
    for rel in &arquivos {
        if let Some((id, tipo, caminho)) = destino_do_swf(rel) {
            linhas.push(entrada(pacote, &id, tipo, &caminho, rel, ""));
        }
    }
    if let Ok(dir) = std::fs::read_dir(pacote.join("idioma")) {
        let mut nomes: Vec<String> = dir.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        nomes.sort();
        for n in nomes.iter().filter(|n| n.ends_with(".json")) {
            let id = n.trim_end_matches(".json");
            linhas.push(entrada(pacote, &format!("idioma/{id}"), "idioma", &format!("idioma/{n}"), "lang", ""));
        }
    }
    let audio = pacote.join("idioma").join(format!("audio_{lingua}.json"));
    let mut sem_audio = Vec::new();
    match std::fs::read_to_string(&audio)
        .map_err(ErroDeDados::from)
        .and_then(|t| retro_dados::destino::idioma_de_json(&t))
    {
        Ok(a) => {
            for (var, tipo, pasta, origem) in [
                ("AUM", "musica", "sons/musicas", "audio/musics.swf"),
                ("AUE", "efeito_sonoro", "sons/efeitos", "audio/effects.swf"),
            ] {
                let Some(itens) = a.get(var) else { continue };
                let pares: Vec<(String, &retro_dados::Valor)> = match itens {
                    retro_dados::Valor::Objeto(o) => o.iter().map(|(k, v)| (k.clone(), v)).collect(),
                    retro_dados::Valor::Lista(l) => l
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| v.campo("f").is_some())
                        .map(|(i, v)| (i.to_string(), v))
                        .collect(),
                    _ => vec![],
                };
                for (id, v) in pares {
                    let Some(f) = v.campo("f").and_then(retro_dados::Valor::como_texto) else { continue };
                    let laco = v.campo("l").and_then(retro_dados::Valor::como_booleano).unwrap_or(false);
                    let vol = v.campo("v").and_then(retro_dados::Valor::como_inteiro).unwrap_or(100);
                    let extra = format!(", \"laco\": {laco}, \"volume\": {vol}");
                    linhas.push(entrada(
                        pacote,
                        &format!("{tipo}/{id}"),
                        tipo,
                        &format!("{pasta}/{f}"),
                        origem,
                        &extra,
                    ));
                }
            }
        }
        Err(_) => sem_audio.push(format!("sem {}: os sons ficam sem entrada até converter o idioma", audio.display())),
    }
    let convertidos = linhas.iter().filter(|l| l.contains("\"convertido\"")).count();
    let texto = format!(
        "{{\"formato\": \"{}\", \"versao_do_jogo\": \"1.39.8\", \"gerado_em\": \"\",\n \"recursos\": [\n{}\n ]}}\n",
        retro_dados::pacote::FORMATO,
        linhas.join(",\n")
    );
    std::fs::create_dir_all(pacote)?;
    std::fs::write(pacote.join(retro_dados::pacote::NOME_DO_INDICE), texto)?;
    let mut faltaram: Vec<String> =
        linhas.iter().filter(|l| l.contains("\"pendente\"")).map(|l| l.trim().to_owned()).collect();
    faltaram.extend(sem_audio);
    Ok(Resumo { convertidos, faltaram })
}
