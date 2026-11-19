//! Folha de quadros, versão 2 (`folha-2`): o formato de destino de toda arte do cliente (figuras, itens, ilustrações,
//! feitiços, gráficos de mapa, interface). Especificação: `ESPECIFICACOES/05-figura.md`.
//!
//! Uma pasta com `folha.json` e páginas `base_<n>.png` (desenho sem a cor do jogador) e, quando a arte é pintada pelo
//! programa, `mascara_<n>.png` (cada ponto com a cor-chave da casa de cor). Cada animação tem quadros do mesmo
//! tamanho, uma âncora (o ponto que fica sobre a origem do símbolo: o centro da célula, para figuras e gráficos de
//! mapa) e, quando há, eventos por quadro (sons, fim) e encaixes de acessório.

use crate::erro::ErroDeDados;
use crate::png::{self, Imagem};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FORMATO: &str = "folha-2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pagina {
    pub base: String,
    pub mascara: Option<String>,
    pub largura: u32,
    pub altura: u32,
}

/// Onde um quadro está: página e canto superior esquerdo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LugarDoQuadro {
    pub pagina: usize,
    pub x: u32,
    pub y: u32,
}

/// Camada de uma animação de montaria: o cavaleiro fica entre a de trás e a da frente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Camada {
    Frente,
    Tras,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Evento {
    /// Som pedido pelo nome; `som` é o id do recurso no índice de sons, quando o nome foi achado.
    Som { nome: String, som: Option<String> },
    /// A animação avisa o programa que acabou.
    Fim,
    /// A linha do tempo para neste quadro.
    Parar,
    /// Um clipe se remove (fim de efeito).
    Remover,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventoNoQuadro {
    pub quadro: usize,
    pub evento: Evento,
}

/// Posição e transformação de um encaixe num quadro: `x`, `y` em pixels relativos ao canto do quadro e a matriz
/// `[a, b, c, d]` (escala, giro, inclinação) do ponto de encaixe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Encaixe {
    pub x: f64,
    pub y: f64,
    pub matriz: [f64; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnimacaoDaFolha {
    pub nome: String,
    pub acao: String,
    pub direcao: String,
    pub camada: Option<Camada>,
    pub largura: u32,
    pub altura: u32,
    pub ancora: (f64, f64),
    pub ancora_conferida: bool,
    pub quadros: Vec<LugarDoQuadro>,
    pub eventos: Vec<EventoNoQuadro>,
    /// Casa do acessório (com direção, ex.: `2:R`) → um encaixe por quadro, ou nenhum naquele quadro.
    pub encaixes: BTreeMap<String, Vec<Option<Encaixe>>>,
    /// Gráficos de mapa: começa num quadro sorteado.
    pub aleatorio: bool,
    /// Número do símbolo (gráficos de mapa), quando o nome é numérico.
    pub numero: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FolhaDeQuadros {
    pub pasta: PathBuf,
    pub origem: String,
    pub zoom: u32,
    pub quadros_por_segundo: f64,
    pub casas_de_cor: BTreeMap<u8, u32>,
    pub chaves_da_mascara: BTreeMap<u8, [u8; 3]>,
    pub paginas: Vec<Pagina>,
    pub animacoes: Vec<AnimacaoDaFolha>,
}

fn f(m: String) -> ErroDeDados {
    ErroDeDados::Formato(format!("folha: {m}"))
}

fn num_u32(v: &Value, campo: &'static str) -> Result<u32, ErroDeDados> {
    v.get(campo).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or(ErroDeDados::CampoAusente(campo))
}

fn texto(v: &Value, campo: &str) -> String {
    v.get(campo).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn nome_seguro(n: &str) -> bool {
    !n.is_empty() && !n.contains('/') && !n.contains('\\') && n != ".." && n != "."
}

fn ler_evento(e: &Value) -> Result<EventoNoQuadro, ErroDeDados> {
    let quadro = e.get("quadro").and_then(Value::as_u64).ok_or(ErroDeDados::CampoAusente("quadro"))? as usize;
    let evento = match e.get("tipo").and_then(Value::as_str) {
        Some("som") => {
            Evento::Som { nome: texto(e, "nome"), som: e.get("som").and_then(Value::as_str).map(str::to_owned) }
        }
        Some("fim") => Evento::Fim,
        Some("parar") => Evento::Parar,
        Some("remover") => Evento::Remover,
        outro => return Err(f(format!("evento desconhecido {outro:?}"))),
    };
    Ok(EventoNoQuadro { quadro, evento })
}

impl FolhaDeQuadros {
    /// Lê `folha.json` (sem abrir as imagens). `pasta` é onde estão as páginas.
    pub fn ler_metadados(pasta: &Path, texto_json: &str) -> Result<Self, ErroDeDados> {
        let v: Value = serde_json::from_str(texto_json).map_err(|e| f(e.to_string()))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMATO) {
            return Err(f(format!("falta formato {FORMATO}")));
        }
        let mut paginas = Vec::new();
        for p in v.get("paginas").and_then(Value::as_array).ok_or(ErroDeDados::CampoAusente("paginas"))? {
            let base = texto(p, "base");
            let mascara = p.get("mascara").and_then(Value::as_str).map(str::to_owned);
            if !nome_seguro(&base) || mascara.as_deref().is_some_and(|m| !nome_seguro(m)) {
                return Err(f(format!("nome de página inválido: {base:?}")));
            }
            paginas.push(Pagina { base, mascara, largura: num_u32(p, "largura")?, altura: num_u32(p, "altura")? });
        }
        let mapa_num = |campo: &str| -> Vec<(u8, Value)> {
            v.get(campo)
                .and_then(Value::as_object)
                .map(|o| o.iter().filter_map(|(k, x)| Some((k.parse::<u8>().ok()?, x.clone()))).collect())
                .unwrap_or_default()
        };
        let casas_de_cor =
            mapa_num("casas_de_cor").into_iter().map(|(k, x)| (k, x.as_u64().unwrap_or(0) as u32)).collect();
        let mut chaves_da_mascara = BTreeMap::new();
        for (k, x) in mapa_num("chaves_da_mascara") {
            let c: Vec<u8> = x.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|n| n as u8).collect();
            if c.len() != 3 {
                return Err(f(format!("chave da casa {k} não é RGB")));
            }
            chaves_da_mascara.insert(k, [c[0], c[1], c[2]]);
        }
        let mut animacoes = Vec::new();
        for a in v.get("animacoes").and_then(Value::as_array).ok_or(ErroDeDados::CampoAusente("animacoes"))? {
            let (largura, altura) = (num_u32(a, "largura")?, num_u32(a, "altura")?);
            let nome = texto(a, "nome");
            let mut quadros = Vec::new();
            for q in a.get("quadros").and_then(Value::as_array).ok_or(ErroDeDados::CampoAusente("quadros"))? {
                let n: Vec<u64> = q.as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
                if n.len() != 3 {
                    return Err(f(format!("{nome}: quadro não é [página, x, y]")));
                }
                let lugar = LugarDoQuadro { pagina: n[0] as usize, x: n[1] as u32, y: n[2] as u32 };
                let pag = paginas
                    .get(lugar.pagina)
                    .ok_or_else(|| f(format!("{nome}: página {} não existe", lugar.pagina)))?;
                if u64::from(lugar.x) + u64::from(largura) > u64::from(pag.largura)
                    || u64::from(lugar.y) + u64::from(altura) > u64::from(pag.altura)
                {
                    return Err(f(format!("{nome}: quadro {} sai da página", quadros.len())));
                }
                quadros.push(lugar);
            }
            if quadros.is_empty() {
                return Err(f(format!("{nome}: animação sem quadros")));
            }
            let ancora = a
                .get("ancora")
                .and_then(Value::as_array)
                .and_then(|p| Some((p.first()?.as_f64()?, p.get(1)?.as_f64()?)))
                .ok_or(ErroDeDados::CampoAusente("ancora"))?;
            let eventos = match a.get("eventos").and_then(Value::as_array) {
                Some(l) => l.iter().map(ler_evento).collect::<Result<Vec<_>, _>>()?,
                None => Vec::new(),
            };
            if let Some(e) = eventos.iter().find(|e| e.quadro >= quadros.len()) {
                return Err(f(format!("{nome}: evento no quadro {} de {}", e.quadro, quadros.len())));
            }
            let mut encaixes = BTreeMap::new();
            if let Some(o) = a.get("encaixes").and_then(Value::as_object) {
                for (casa, lista) in o {
                    let l: Vec<Option<Encaixe>> = lista
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|e| {
                            let n: Vec<f64> = e.as_array()?.iter().filter_map(Value::as_f64).collect();
                            (n.len() == 6).then(|| Encaixe { x: n[0], y: n[1], matriz: [n[2], n[3], n[4], n[5]] })
                        })
                        .collect();
                    if l.len() != quadros.len() {
                        return Err(f(format!("{nome}: encaixe {casa} com {} quadros", l.len())));
                    }
                    encaixes.insert(casa.clone(), l);
                }
            }
            animacoes.push(AnimacaoDaFolha {
                acao: texto(a, "acao"),
                direcao: texto(a, "direcao"),
                camada: match a.get("camada").and_then(Value::as_str) {
                    Some("frente") => Some(Camada::Frente),
                    Some("tras") => Some(Camada::Tras),
                    _ => None,
                },
                largura,
                altura,
                ancora,
                ancora_conferida: a.get("ancora_conferida").and_then(Value::as_bool).unwrap_or(false),
                quadros,
                eventos,
                encaixes,
                aleatorio: a.get("aleatorio").and_then(Value::as_bool).unwrap_or(false),
                numero: a.get("numero").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()),
                nome,
            });
        }
        Ok(FolhaDeQuadros {
            pasta: pasta.to_owned(),
            origem: texto(&v, "origem"),
            zoom: num_u32(&v, "zoom")?,
            quadros_por_segundo: v.get("quadros_por_segundo").and_then(Value::as_f64).unwrap_or(0.0),
            casas_de_cor,
            chaves_da_mascara,
            paginas,
            animacoes,
        })
    }

    /// Abre a pasta e confere que cada página existe e tem o tamanho declarado (máscara igual à base).
    pub fn abrir(pasta: &Path) -> Result<Self, ErroDeDados> {
        let folha = Self::ler_metadados(pasta, &std::fs::read_to_string(pasta.join("folha.json"))?)?;
        for p in &folha.paginas {
            for arq in std::iter::once(&p.base).chain(p.mascara.as_ref()) {
                let t = png::tamanho(&std::fs::read(pasta.join(arq))?)?;
                if t != (p.largura, p.altura) {
                    return Err(f(format!("{arq} tem {t:?}, declarado {}x{}", p.largura, p.altura)));
                }
            }
        }
        Ok(folha)
    }

    pub fn animacao(&self, nome: &str) -> Option<&AnimacaoDaFolha> {
        self.animacoes.iter().find(|a| a.nome == nome)
    }

    /// Lê a página `n` (base e, se houver, máscara).
    pub fn pagina(&self, n: usize) -> Result<(Imagem, Option<Imagem>), ErroDeDados> {
        let p = self.paginas.get(n).ok_or_else(|| f(format!("página {n} não existe")))?;
        let base = png::ler(&std::fs::read(self.pasta.join(&p.base))?)?;
        let mascara = match &p.mascara {
            Some(m) => Some(png::ler(&std::fs::read(self.pasta.join(m))?)?),
            None => None,
        };
        Ok((base, mascara))
    }

    /// Recorta um quadro de uma página já lida.
    pub fn quadro(&self, pagina: &Imagem, animacao: &AnimacaoDaFolha, i: usize) -> Option<Imagem> {
        let l = animacao.quadros.get(i)?;
        pagina.recorte(l.x, l.y, animacao.largura, animacao.altura)
    }

    /// Casa de cor de um ponto da máscara (cor-chave mais próxima, tolerância de 96 por distância).
    pub fn casa_do_ponto(&self, rgba: [u8; 4]) -> Option<u8> {
        if rgba[3] < 128 {
            return None;
        }
        let dist = |c: &[u8; 3]| (0..3).map(|i| (i32::from(c[i]) - i32::from(rgba[i])).pow(2)).sum::<i32>();
        self.chaves_da_mascara.iter().map(|(k, c)| (dist(c), *k)).filter(|(d, _)| *d < 96 * 96).min().map(|(_, k)| k)
    }

    /// Eventos de som de uma animação, na ordem.
    pub fn sons(animacao: &AnimacaoDaFolha) -> impl Iterator<Item = (usize, &str, Option<&str>)> {
        animacao.eventos.iter().filter_map(|e| match &e.evento {
            Evento::Som { nome, som } => Some((e.quadro, nome.as_str(), som.as_deref())),
            _ => None,
        })
    }
}
