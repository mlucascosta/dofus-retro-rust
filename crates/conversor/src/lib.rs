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

/// Onde um arquivo do cliente vai parar no pacote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destino {
    pub id: String,
    pub tipo: &'static str,
    /// Caminho no pacote (pasta de folha, arquivo de texto ou JSON).
    pub caminho: String,
    /// Uma de `retro_dados::pacote::FAMILIAS`.
    pub familia: &'static str,
}

const ICONES: [&str; 8] = ["challenges", "jobs", "alignments", "smileys", "emotes", "gifts", "extra", "auras"];
const PROGRAMA: [&str; 4] = ["loader", "preloader", "modules/core", "modules/soma"];

/// Destino de cada `.swf` do cliente (mesma regra de `destino_de` nos conversores da ferramentas externas). Idioma e áudio não
/// têm destino por arquivo: entram pelos JSON de idioma e pelo índice de sons.
pub fn destino_do_swf(rel: &str) -> Option<Destino> {
    let sem = rel.strip_suffix(".swf")?;
    let p: Vec<&str> = sem.split('/').collect();
    let resto = p.get(2..).map(|r| r.join("/")).unwrap_or_default();
    let d = |id: String, tipo, caminho: String, familia| Some(Destino { id, tipo, caminho, familia });
    match p.as_slice() {
        ["data", "maps", nome] => {
            let n = nome.trim_end_matches('X');
            d(format!("mapa/{n}"), "mapa", format!("mapas/{n}.txt"), "mapas")
        }
        ["data", "lang", ..] | ["audio", ..] => None,
        ["clips", "sprites", ..] => d(format!("figura/{resto}"), "figura", format!("figuras/{resto}"), "figuras"),
        ["clips", "items", ..] => d(format!("item/{resto}"), "item", format!("itens/{resto}"), "itens"),
        ["clips", "spells", ..] => d(format!("feitico/{resto}"), "feitico", format!("feiticos/{resto}"), "feiticos"),
        ["clips", "artworks", sub, ..] => d(
            format!("ilustracao/{resto}"),
            "ilustracao",
            format!("ilustracoes/{resto}"),
            if *sub == "big" { "ilustracoes_big" } else { "ilustracoes_outras" },
        ),
        ["clips", "gfx", ..] => d(
            format!("grafico_de_mapa/{resto}"),
            "grafico_de_mapa",
            format!("graficos-de-mapa/{resto}"),
            "graficos_de_mapa",
        ),
        ["clips", "maps", ..] => d(
            format!("grafico_de_mapa/fundos/{resto}"),
            "grafico_de_mapa",
            format!("graficos-de-mapa/fundos/{resto}"),
            "graficos_de_mapa",
        ),
        ["data", "docs", nome] => {
            d(format!("documento/{nome}"), "documento", format!("documentos/{nome}.json"), "documentos")
        }
        ["data", "tutorials", nome] => {
            d(format!("tutorial/{nome}"), "tutorial", format!("tutoriais/{nome}.json"), "tutoriais")
        }
        _ if PROGRAMA.contains(&sem) => {
            let n = p.last().copied().unwrap_or_default();
            d(format!("programa/{n}"), "interface", format!("interface/programa/{n}"), "programa")
        }
        _ => {
            let familia = match p.as_slice() {
                ["clips", _] => "clips_soltos",
                ["clips", "emblems", ..] => "emblemas",
                ["clips", "cinematics", ..] => "cinematicas",
                ["clips", pasta, ..] if ICONES.contains(pasta) => "icones",
                ["data", "docs", ..] => "documentos",
                _ => "outros",
            };
            d(format!("interface/{sem}"), "interface", format!("interface/{sem}"), familia)
        }
    }
}

/// Último registro de cada trabalho nos arquivos `<pacote>/_conversao/*.jsonl` dos conversores: id → motivo da falha
/// (só os que falharam por último).
pub fn falhas_registradas(pacote: &Path) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Ok(dir) = std::fs::read_dir(pacote.join("_conversao")) else { return out };
    let mut arqs: Vec<_> =
        dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).collect();
    arqs.sort();
    for a in arqs {
        let Ok(t) = std::fs::read_to_string(&a) else { continue };
        for linha in t.lines() {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(linha) else { continue };
            let id = v.get("id").and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
            if v.get("estado").and_then(serde_json::Value::as_str) == Some("falhou") {
                let m = v.get("motivo").and_then(serde_json::Value::as_str).unwrap_or("falhou").to_owned();
                out.insert(id, m);
            } else {
                out.remove(&id);
            }
        }
    }
    out
}

fn existe(pacote: &Path, caminho: &str) -> bool {
    let p = pacote.join(caminho);
    if p.is_dir() {
        std::fs::read_dir(&p).map(|mut d| d.next().is_some()).unwrap_or(false)
    } else {
        p.is_file()
    }
}

struct Linhas<'a> {
    pacote: &'a Path,
    falhas: HashMap<String, String>,
    linhas: Vec<String>,
}

impl Linhas<'_> {
    fn entrada(&mut self, id: &str, tipo: &str, caminho: &str, origem: &str, familia: &str, extra: &str) {
        let q = |s: &str| serde_json::Value::String(s.to_owned()).to_string();
        let estado = if existe(self.pacote, caminho) {
            "\"estado\": \"convertido\"".to_owned()
        } else if let Some(m) = self.falhas.get(id) {
            format!("\"estado\": \"falhou\", \"motivo\": {}", q(m))
        } else {
            "\"estado\": \"pendente\"".to_owned()
        };
        self.linhas.push(format!(
            "  {{\"id\": {}, \"tipo\": {}, \"caminho\": {}, \"origem\": {}, \"familia\": {}, {estado}{extra}}}",
            q(id),
            q(tipo),
            q(caminho),
            q(origem),
            q(familia)
        ));
    }
}

/// Gera `pacote.json`: uma entrada para cada SWF do cliente, cada arquivo de idioma convertido e cada som (do índice
/// `sons/sons.json`, se os sons já foram extraídos; senão, das listas do idioma `audio`). Cada entrada sai
/// `convertido` se o destino existe, `falhou` se o registro do conversor diz que falhou, senão `pendente`.
pub fn gerar_indice(cliente: &Path, pacote: &Path, lingua: &str) -> Result<Resumo, ErroDeDados> {
    let mut l = Linhas { pacote, falhas: falhas_registradas(pacote), linhas: Vec::new() };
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
        if let Some(d) = destino_do_swf(rel) {
            l.entrada(&d.id, d.tipo, &d.caminho, rel, d.familia, "");
        }
    }
    if let Ok(dir) = std::fs::read_dir(pacote.join("idioma")) {
        let mut nomes: Vec<String> = dir.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        nomes.sort();
        for n in nomes.iter().filter(|n| n.ends_with(".json")) {
            let id = n.trim_end_matches(".json");
            l.entrada(&format!("idioma/{id}"), "idioma", &format!("idioma/{n}"), "lang", "idioma", "");
        }
    }
    let mut avisos = Vec::new();
    let indice_de_sons = pacote.join("sons").join("sons.json");
    if let Ok(t) = std::fs::read_to_string(&indice_de_sons) {
        let sons = retro_dados::som::IndiceDeSons::ler(&t)?;
        for s in &sons.sons {
            let (tipo, origem, familia) = match s.tipo {
                retro_dados::som::TipoDeSom::Musica => ("musica", "audio/musics.swf", "musicas"),
                retro_dados::som::TipoDeSom::Efeito => ("efeito_sonoro", "audio/effects.swf", "efeitos_sonoros"),
            };
            let extra = format!(", \"laco\": {}, \"volume\": {}", s.laco, s.volume);
            let caminho = s.arquivo.clone().unwrap_or_else(|| format!("sons/sem-arquivo/{}", s.nome));
            l.entrada(&s.id, tipo, &caminho, origem, familia, &extra);
        }
    } else {
        sons_do_idioma(&mut l, pacote, lingua, &mut avisos);
    }
    let convertidos = l.linhas.iter().filter(|x| x.contains("\"convertido\"")).count();
    let texto = format!(
        "{{\"formato\": \"{}\", \"versao_do_jogo\": \"1.39.8\", \"gerado_em\": \"\",\n \"recursos\": [\n{}\n ]}}\n",
        retro_dados::pacote::FORMATO,
        l.linhas.join(",\n")
    );
    std::fs::create_dir_all(pacote)?;
    std::fs::write(pacote.join(retro_dados::pacote::NOME_DO_INDICE), texto)?;
    let mut faltaram: Vec<String> =
        l.linhas.iter().filter(|x| !x.contains("\"convertido\"")).map(|x| x.trim().to_owned()).collect();
    faltaram.extend(avisos);
    Ok(Resumo { convertidos, faltaram })
}

/// Sons pelas listas do idioma `audio` (antes de os sons serem extraídos).
fn sons_do_idioma(l: &mut Linhas, pacote: &Path, lingua: &str, avisos: &mut Vec<String>) {
    let audio = pacote.join("idioma").join(format!("audio_{lingua}.json"));
    let Ok(a) = std::fs::read_to_string(&audio)
        .map_err(ErroDeDados::from)
        .and_then(|t| retro_dados::destino::idioma_de_json(&t))
    else {
        avisos.push(format!("sem {}: os sons ficam sem entrada até converter o idioma", audio.display()));
        return;
    };
    for (var, tipo, pasta, origem, familia) in [
        ("AUM", "musica", "sons/musicas", "audio/musics.swf", "musicas"),
        ("AUE", "efeito_sonoro", "sons/efeitos", "audio/effects.swf", "efeitos_sonoros"),
    ] {
        let Some(itens) = a.get(var) else { continue };
        let pares: Vec<(String, &retro_dados::Valor)> = match itens {
            retro_dados::Valor::Objeto(o) => o.iter().map(|(k, v)| (k.clone(), v)).collect(),
            retro_dados::Valor::Lista(l) => {
                l.iter().enumerate().filter(|(_, v)| v.campo("f").is_some()).map(|(i, v)| (i.to_string(), v)).collect()
            }
            _ => vec![],
        };
        for (id, v) in pares {
            let Some(f) = v.campo("f").and_then(retro_dados::Valor::como_texto) else { continue };
            let laco = v.campo("l").and_then(retro_dados::Valor::como_booleano).unwrap_or(false);
            let vol = v.campo("v").and_then(retro_dados::Valor::como_inteiro).unwrap_or(100);
            let extra = format!(", \"laco\": {laco}, \"volume\": {vol}");
            l.entrada(&format!("{tipo}/{id}"), tipo, &format!("{pasta}/{f}"), origem, familia, &extra);
        }
    }
}

/// Documentos e tutoriais (`data/docs/*.swf`, `data/tutorials/*.swf`): o código de cada arquivo só monta campos
/// (título, páginas, ações do tutorial); vira JSON `documento-1` (mesmo desenho do idioma).
pub fn converter_documentos(cliente: &Path, saida: &Path) -> Result<Resumo, ErroDeDados> {
    let mut r = Resumo::default();
    for (pasta, destino) in [("data/docs", "documentos"), ("data/tutorials", "tutoriais")] {
        let Ok(dir) = std::fs::read_dir(cliente.join(pasta)) else { continue };
        let alvo = saida.join(destino);
        std::fs::create_dir_all(&alvo)?;
        let mut arqs: Vec<_> =
            dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "swf")).collect();
        arqs.sort();
        for p in arqs {
            let nome = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let convertido = std::fs::read(&p)
                .map_err(ErroDeDados::from)
                .and_then(|b| retro_dados::avm1::variaveis_do_arquivo(&retro_dados::swf::ArquivoSwf::ler(&b)?));
            match convertido {
                Ok(v) => {
                    let json =
                        retro_dados::destino::idioma_para_json(&retro_dados::idioma::ArquivoDeIdioma { variaveis: v })
                            .replacen("idioma-1", "documento-1", 1);
                    std::fs::write(alvo.join(format!("{nome}.json")), json)?;
                    r.convertidos += 1;
                }
                Err(e) => r.faltaram.push(format!("{pasta}/{nome}.swf: {e}")),
            }
        }
    }
    Ok(r)
}

/// Tabela de completude por família, lida do índice.
pub fn tabela_de_completude(pacote: &Path) -> Result<String, ErroDeDados> {
    let p = retro_dados::pacote::Pacote::abrir(pacote)?;
    let mut s = format!(
        "{:<20} {:>8} {:>11} {:>7} {:>9} {:>6}\n",
        "família", "total", "convertidos", "falhas", "pendentes", "%"
    );
    let (mut t, mut c, mut f) = (0, 0, 0);
    for (fam, total, ok, falhas) in p.completude() {
        if total == 0 && !retro_dados::pacote::FAMILIAS.contains(&fam.as_str()) {
            continue;
        }
        let pct = if total == 0 { 0.0 } else { ok as f64 * 100.0 / total as f64 };
        s.push_str(&format!(
            "{:<20} {:>8} {:>11} {:>7} {:>9} {:>5.1}%\n",
            fam,
            total,
            ok,
            falhas,
            total - ok - falhas,
            pct
        ));
        (t, c, f) = (t + total, c + ok, f + falhas);
    }
    let pct = if t == 0 { 0.0 } else { c as f64 * 100.0 / t as f64 };
    s.push_str(&format!("{:<20} {:>8} {:>11} {:>7} {:>9} {:>5.1}%\n", "TOTAL", t, c, f, t - c - f, pct));
    Ok(s)
}
