//! Formatos de destino: o que o jogo em Rust lê no lugar dos arquivos SWF. Especificação em
//! `ESPECIFICACOES/04-destino-dos-swf.md`.
//!
//! Os arquivos convertidos (arte e dados da Ankama) ficam numa pasta de dados fora do repositório, indicada pela
//! variável de ambiente [`VARIAVEL_DA_PASTA`]. Nada convertido é embutido no código.

use crate::erro::ErroDeDados;
use crate::idioma::ArquivoDeIdioma;
use crate::mapa::{ArquivoDeMapa, Celula};
use crate::valor::Valor;
use serde_json::{Map, Number, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Variável de ambiente com a pasta de dados convertidos.
pub const VARIAVEL_DA_PASTA: &str = "DOFUS_RETRO_DADOS";

/// A pasta de dados convertidos, se configurada.
pub fn pasta_de_dados() -> Option<PathBuf> {
    std::env::var_os(VARIAVEL_DA_PASTA).map(PathBuf::from)
}

fn erro_json(e: serde_json::Error) -> ErroDeDados {
    ErroDeDados::Formato(format!("JSON: {e}"))
}

// ---------------------------------------------------------------- idioma

/// Valor → JSON. Números inteiros viram inteiros; os demais, números com fração.
pub fn valor_para_json(v: &Valor) -> Value {
    match v {
        Valor::Indefinido | Valor::Nulo => Value::Null,
        Valor::Booleano(b) => Value::Bool(*b),
        Valor::Inteiro(i) => Value::from(*i),
        Valor::Numero(n) => Number::from_f64(*n).map_or(Value::Null, Value::Number),
        Valor::Texto(s) => Value::String(s.clone()),
        Valor::Lista(l) => Value::Array(l.iter().map(valor_para_json).collect()),
        Valor::Objeto(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), valor_para_json(v))).collect()),
    }
}

/// JSON → Valor (caminho inverso de [`valor_para_json`]; indefinido e nulo voltam como nulo).
pub fn valor_de_json(v: &Value) -> Valor {
    match v {
        Value::Null => Valor::Nulo,
        Value::Bool(b) => Valor::Booleano(*b),
        Value::Number(n) => match n.as_i64().and_then(|i| i32::try_from(i).ok()) {
            Some(i) => Valor::Inteiro(i),
            None => Valor::Numero(n.as_f64().unwrap_or(f64::NAN)),
        },
        Value::String(s) => Valor::Texto(s.clone()),
        Value::Array(l) => Valor::Lista(l.iter().map(valor_de_json).collect()),
        Value::Object(o) => Valor::Objeto(o.iter().map(|(k, v)| (k.clone(), valor_de_json(v))).collect()),
    }
}

/// Idioma convertido: um objeto JSON `{ "formato": "idioma-1", "variaveis": { ... } }`.
pub fn idioma_para_json(a: &ArquivoDeIdioma) -> String {
    let mut m = Map::new();
    m.insert("formato".into(), Value::from("idioma-1"));
    m.insert(
        "variaveis".into(),
        Value::Object(a.variaveis.iter().map(|(k, v)| (k.clone(), valor_para_json(v))).collect()),
    );
    serde_json::to_string(&Value::Object(m)).expect("JSON em memória não falha")
}

pub fn idioma_de_json(texto: &str) -> Result<ArquivoDeIdioma, ErroDeDados> {
    variaveis_de_json(texto, "idioma-1")
}

/// Documento ou tutorial convertido (`documento-1`, mesmo desenho do idioma). Ver `ESPECIFICACOES/10`.
pub fn documento_de_json(texto: &str) -> Result<ArquivoDeIdioma, ErroDeDados> {
    variaveis_de_json(texto, "documento-1")
}

fn variaveis_de_json(texto: &str, formato: &str) -> Result<ArquivoDeIdioma, ErroDeDados> {
    let v: Value = serde_json::from_str(texto).map_err(erro_json)?;
    if v.get("formato").and_then(Value::as_str) != Some(formato) {
        return Err(ErroDeDados::Formato(format!("falta formato {formato}")));
    }
    let vars = v.get("variaveis").and_then(Value::as_object).ok_or(ErroDeDados::CampoAusente("variaveis"))?;
    Ok(ArquivoDeIdioma { variaveis: vars.iter().map(|(k, v)| (k.clone(), valor_de_json(v))).collect() })
}

// ---------------------------------------------------------------- mapa claro

/// Mapa convertido: linhas `campo = valor` e, por último, `mapData = <células em claro>`.
/// É o mesmo texto que a ferramenta de decifração da ferramentas externas grava em `mapas-decifrados/`.
#[derive(Debug, Clone, PartialEq)]
pub struct MapaClaro {
    pub id: u32,
    pub largura: u32,
    pub altura: u32,
    /// Os outros campos do cabeçalho (fundo, ambiente, música, ao ar livre, capacidades), como texto.
    pub campos: BTreeMap<String, String>,
    pub celulas: Vec<Celula>,
}

impl MapaClaro {
    /// Monta a partir do arquivo original e da chave (é o conversor).
    pub fn de_arquivo(m: &ArquivoDeMapa, chave_hex: &str) -> Result<Self, ErroDeDados> {
        let mut campos = BTreeMap::new();
        for k in ["backgroundNum", "ambianceId", "musicId", "bOutdoor", "capabilities"] {
            if let Some(v) = m.variaveis.get(k) {
                campos.insert(k.to_owned(), v.to_string());
            }
        }
        Ok(MapaClaro { id: m.id, largura: m.largura, altura: m.altura, campos, celulas: m.celulas(chave_hex)? })
    }

    pub fn escrever(&self) -> String {
        let mut s = format!("id = {}\nwidth = {}\nheight = {}\n", self.id, self.largura, self.altura);
        for (k, v) in &self.campos {
            s.push_str(&format!("{k} = {v}\n"));
        }
        s.push_str("mapData = ");
        for c in &self.celulas {
            s.push_str(&c.texto());
        }
        s.push('\n');
        s
    }

    pub fn ler(texto: &str) -> Result<Self, ErroDeDados> {
        let mut campos = BTreeMap::new();
        let mut dados = None;
        for linha in texto.lines() {
            let Some((k, v)) = linha.split_once(" = ") else { continue };
            if k == "mapData" {
                dados = Some(v.trim().to_owned());
            } else {
                campos.insert(k.trim().to_owned(), v.trim().to_owned());
            }
        }
        let mut tirar = |k: &'static str| -> Result<u32, ErroDeDados> {
            campos.remove(k).and_then(|v| v.parse().ok()).ok_or(ErroDeDados::CampoAusente(k))
        };
        let (id, largura, altura) = (tirar("id")?, tirar("width")?, tirar("height")?);
        let celulas = crate::mapa::ler_celulas(&dados.ok_or(ErroDeDados::CampoAusente("mapData"))?)?;
        Ok(MapaClaro { id, largura, altura, campos, celulas })
    }
}

// ---------------------------------------------------------------- figura

/// Retângulo em pixels na folha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retangulo {
    pub x: u32,
    pub y: u32,
    pub largura: u32,
    pub altura: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Animacao {
    pub nome: String,
    pub acao: String,
    /// `S`, `R`, `L`, `F`, `B` ou vazio.
    pub direcao: String,
    pub largura: u32,
    pub altura: u32,
    /// Ponto do quadro que fica sobre o centro da célula, se conhecido.
    pub ancora: Option<(f64, f64)>,
    pub ancora_conferida: bool,
    /// Canto superior esquerdo de cada quadro na folha.
    pub posicoes: Vec<(u32, u32)>,
}

impl Animacao {
    pub fn quadro(&self, i: usize) -> Option<Retangulo> {
        self.posicoes.get(i).map(|&(x, y)| Retangulo { x, y, largura: self.largura, altura: self.altura })
    }
}

/// Figura convertida: pasta com `folha.json`, `base.png` (desenho sem a cor do jogador) e `mascara.png` (mesma grade;
/// a cor de cada ponto diz a casa de cor). Ver `ESPECIFICACOES/05-figura.md`.
#[derive(Debug, Clone, PartialEq)]
pub struct Folha {
    pub figura: String,
    pub zoom: u32,
    pub quadros_por_segundo: f64,
    /// Casa de cor → quantas peças pintáveis usam essa casa.
    pub casas_de_cor: BTreeMap<u8, u32>,
    /// Casa de cor → cor-chave (RGB) com que a casa aparece na máscara.
    pub chaves_da_mascara: BTreeMap<u8, [u8; 3]>,
    pub animacoes: Vec<Animacao>,
    /// Tamanho de `base.png` e `mascara.png` (iguais).
    pub tamanho_da_folha: (u32, u32),
}

/// Largura e altura de um PNG, lidas do cabeçalho (sem decodificar a imagem).
pub fn tamanho_png(bytes: &[u8]) -> Result<(u32, u32), ErroDeDados> {
    const ASSINATURA: &[u8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < 24 || &bytes[..8] != ASSINATURA || &bytes[12..16] != b"IHDR" {
        return Err(ErroDeDados::Formato("não é PNG".into()));
    }
    let n = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    Ok((n(16), n(20)))
}

fn u(v: &Value, campo: &'static str) -> Result<u32, ErroDeDados> {
    v.get(campo).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or(ErroDeDados::CampoAusente(campo))
}

impl Folha {
    /// Lê só os metadados.
    pub fn ler_metadados(texto: &str, tamanho_da_folha: (u32, u32)) -> Result<Self, ErroDeDados> {
        let v: Value = serde_json::from_str(texto).map_err(erro_json)?;
        let mapa_num = |campo: &'static str| -> Result<Vec<(u8, &Value)>, ErroDeDados> {
            let o = v.get(campo).and_then(Value::as_object).ok_or(ErroDeDados::CampoAusente(campo))?;
            o.iter()
                .map(|(k, x)| {
                    k.parse::<u8>().map(|k| (k, x)).map_err(|_| ErroDeDados::Formato(format!("{campo}: {k}")))
                })
                .collect()
        };
        let casas_de_cor =
            mapa_num("casas_de_cor")?.into_iter().map(|(k, x)| (k, x.as_u64().unwrap_or(0) as u32)).collect();
        let mut chaves_da_mascara = BTreeMap::new();
        for (k, x) in mapa_num("chaves_da_mascara")? {
            let c: Vec<u8> = x.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|n| n as u8).collect();
            if c.len() != 3 {
                return Err(ErroDeDados::Formato(format!("chave da casa {k} não é RGB")));
            }
            chaves_da_mascara.insert(k, [c[0], c[1], c[2]]);
        }
        let mut animacoes = Vec::new();
        for a in v.get("animacoes").and_then(Value::as_array).ok_or(ErroDeDados::CampoAusente("animacoes"))? {
            let texto = |c: &str| a.get(c).and_then(Value::as_str).unwrap_or_default().to_owned();
            let posicoes: Vec<(u32, u32)> = a
                .get("posicoes")
                .and_then(Value::as_array)
                .ok_or(ErroDeDados::CampoAusente("posicoes"))?
                .iter()
                .map(|p| (p[0].as_u64().unwrap_or(0) as u32, p[1].as_u64().unwrap_or(0) as u32))
                .collect();
            let anim = Animacao {
                nome: texto("nome"),
                acao: texto("acao"),
                direcao: texto("direcao"),
                largura: u(a, "largura")?,
                altura: u(a, "altura")?,
                ancora: a
                    .get("ancora")
                    .and_then(Value::as_array)
                    .and_then(|p| Some((p.first()?.as_f64()?, p.get(1)?.as_f64()?))),
                ancora_conferida: a.get("ancora_conferida_pelo_tamanho").and_then(Value::as_bool).unwrap_or(false),
                posicoes,
            };
            if u(a, "quadros")? as usize != anim.posicoes.len() {
                return Err(ErroDeDados::Formato(format!("{}: quadros não bate com posicoes", anim.nome)));
            }
            for (i, p) in anim.posicoes.iter().enumerate() {
                if p.0 + anim.largura > tamanho_da_folha.0 || p.1 + anim.altura > tamanho_da_folha.1 {
                    return Err(ErroDeDados::Formato(format!("{}: quadro {i} sai da folha", anim.nome)));
                }
            }
            animacoes.push(anim);
        }
        Ok(Folha {
            figura: v.get("figura").and_then(Value::as_str).unwrap_or_default().to_owned(),
            zoom: u(&v, "zoom")?,
            quadros_por_segundo: v.get("quadros_por_segundo").and_then(Value::as_f64).unwrap_or(0.0),
            casas_de_cor,
            chaves_da_mascara,
            animacoes,
            tamanho_da_folha,
        })
    }

    /// Lê uma pasta de figura convertida e confere que base e máscara existem e têm o mesmo tamanho.
    pub fn abrir(pasta: &Path) -> Result<Self, ErroDeDados> {
        let base = tamanho_png(&std::fs::read(pasta.join("base.png"))?)?;
        let mascara = tamanho_png(&std::fs::read(pasta.join("mascara.png"))?)?;
        if base != mascara {
            return Err(ErroDeDados::Formato(format!("base {base:?} e máscara {mascara:?} de tamanhos diferentes")));
        }
        Self::ler_metadados(&std::fs::read_to_string(pasta.join("folha.json"))?, base)
    }

    pub fn animacao(&self, nome: &str) -> Option<&Animacao> {
        self.animacoes.iter().find(|a| a.nome == nome)
    }

    /// Casa de cor de um ponto da máscara (a cor mais próxima entre as chaves; nenhuma se transparente ou longe).
    pub fn casa_do_ponto(&self, rgba: [u8; 4]) -> Option<u8> {
        if rgba[3] < 128 {
            return None;
        }
        let dist = |c: &[u8; 3]| (0..3).map(|i| (i32::from(c[i]) - i32::from(rgba[i])).pow(2)).sum::<i32>();
        self.chaves_da_mascara.iter().map(|(k, c)| (dist(c), *k)).filter(|(d, _)| *d < 96 * 96).min().map(|(_, k)| k)
    }
}
