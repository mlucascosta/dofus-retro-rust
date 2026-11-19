//! Sons: o índice `sons/sons.json` (formato `sons-1`), a leitura do cabeçalho dos quadros MP3 (para conferir e medir
//! a duração) e a regra de qual música e ambiente tocam num mapa. Especificação: `ESPECIFICACOES/07-sons.md`.

use crate::destino::MapaClaro;
use crate::erro::ErroDeDados;
use serde_json::Value;
use std::collections::BTreeMap;

pub const FORMATO: &str = "sons-1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDeSom {
    Musica,
    Efeito,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Som {
    /// `musica/32`, `efeito_sonoro/12`, ou `efeito_sonoro/nome/<nome>` para os que só têm nome.
    pub id: String,
    pub tipo: TipoDeSom,
    /// Número no idioma `audio`, quando tem.
    pub numero: Option<u32>,
    pub nome: String,
    /// Caminho relativo no pacote; nenhum se o idioma cita um som que o arquivo de sons não tem.
    pub arquivo: Option<String>,
    pub laco: bool,
    pub volume: u8,
    pub deslocamento: f64,
    pub duracao_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ambiente {
    pub numero: u32,
    /// Sons de fundo, em laço.
    pub fundo: Vec<String>,
    /// Sons esporádicos, sorteados a cada intervalo.
    pub esporadicos: Vec<String>,
    pub intervalo_s: (f64, f64),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct IndiceDeSons {
    pub sons: Vec<Som>,
    /// Nome legível ou nome de arquivo (minúsculo) → id do som.
    pub nomes: BTreeMap<String, String>,
    pub ambientes: Vec<Ambiente>,
}

fn erro(m: String) -> ErroDeDados {
    ErroDeDados::Formato(format!("sons: {m}"))
}

impl IndiceDeSons {
    pub fn ler(texto: &str) -> Result<Self, ErroDeDados> {
        let v: Value = serde_json::from_str(texto).map_err(|e| erro(e.to_string()))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMATO) {
            return Err(erro(format!("falta formato {FORMATO}")));
        }
        let txt = |o: &Value, c: &str| o.get(c).and_then(Value::as_str).unwrap_or_default().to_owned();
        let mut sons = Vec::new();
        for s in v.get("sons").and_then(Value::as_array).ok_or(ErroDeDados::CampoAusente("sons"))? {
            let tipo = match s.get("tipo").and_then(Value::as_str) {
                Some("musica") => TipoDeSom::Musica,
                Some("efeito_sonoro") => TipoDeSom::Efeito,
                t => return Err(erro(format!("tipo {t:?}"))),
            };
            let arquivo = s.get("arquivo").and_then(Value::as_str).map(str::to_owned);
            if arquivo.as_deref().is_some_and(|a| a.split('/').any(|p| p == ".." || p.is_empty())) {
                return Err(erro(format!("caminho inválido {arquivo:?}")));
            }
            sons.push(Som {
                id: txt(s, "id"),
                tipo,
                numero: s.get("numero").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()),
                nome: txt(s, "nome"),
                arquivo,
                laco: s.get("laco").and_then(Value::as_bool).unwrap_or(false),
                volume: s.get("volume").and_then(Value::as_u64).map_or(100, |n| n.min(100) as u8),
                deslocamento: s.get("deslocamento").and_then(Value::as_f64).unwrap_or(0.0),
                duracao_ms: s.get("duracao_ms").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()),
            });
        }
        let nomes = v
            .get("nomes")
            .and_then(Value::as_object)
            .map(|o| o.iter().filter_map(|(k, x)| Some((k.to_lowercase(), x.as_str()?.to_owned()))).collect())
            .unwrap_or_default();
        let lista = |a: &Value, c: &str| -> Vec<String> {
            a.get(c)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        };
        let ambientes = v
            .get("ambientes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|a| {
                Some(Ambiente {
                    numero: u32::try_from(a.get("numero")?.as_u64()?).ok()?,
                    fundo: lista(a, "fundo"),
                    esporadicos: lista(a, "esporadicos"),
                    intervalo_s: (
                        a.get("intervalo_min_s").and_then(Value::as_f64).unwrap_or(0.0),
                        a.get("intervalo_max_s").and_then(Value::as_f64).unwrap_or(0.0),
                    ),
                })
            })
            .collect();
        Ok(IndiceDeSons { sons, nomes, ambientes })
    }

    pub fn som(&self, id: &str) -> Option<&Som> {
        self.sons.iter().find(|s| s.id == id)
    }

    pub fn musica(&self, numero: u32) -> Option<&Som> {
        self.sons.iter().find(|s| s.tipo == TipoDeSom::Musica && s.numero == Some(numero))
    }

    pub fn efeito(&self, numero: u32) -> Option<&Som> {
        self.sons.iter().find(|s| s.tipo == TipoDeSom::Efeito && s.numero == Some(numero))
    }

    /// Som pedido pelo nome (nome legível do idioma, nome do arquivo ou nome exportado; sem diferença de caixa).
    pub fn por_nome(&self, nome: &str) -> Option<&Som> {
        self.nomes.get(&nome.to_lowercase()).and_then(|id| self.som(id))
    }

    pub fn ambiente(&self, numero: u32) -> Option<&Ambiente> {
        self.ambientes.iter().find(|a| a.numero == numero)
    }
}

/// O que toca ao entrar num mapa: a música do mapa (em laço) e o ambiente, quando o número é maior que zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrilhaDoMapa {
    pub musica: Option<u32>,
    pub ambiente: Option<u32>,
}

/// Regra lida do programa original: ao terminar de carregar o mapa, se `ambianceId` > 0 começa esse ambiente; se
/// `musicId` > 0 começa essa música em laço. Mapa com 0 não troca o que está tocando. Ao fim de uma luta, volta a
/// música do mapa. (A música de luta vem de outra tabela; ver a especificação.)
pub fn trilha_do_mapa(mapa: &MapaClaro) -> TrilhaDoMapa {
    let n = |k: &str| mapa.campos.get(k).and_then(|v| v.trim().parse::<i64>().ok()).filter(|v| *v > 0);
    TrilhaDoMapa {
        musica: n("musicId").and_then(|v| u32::try_from(v).ok()),
        ambiente: n("ambianceId").and_then(|v| u32::try_from(v).ok()),
    }
}

// ---------------------------------------------------------------- MP3

/// Cabeçalho de um quadro MP3 (MPEG 1, 2 ou 2.5, camada III).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuadroMp3 {
    pub taxa: u32,
    pub kbps: u32,
    pub canais: u8,
    pub amostras: u32,
    pub tamanho: usize,
}

/// Lê o cabeçalho de quadro em `b[0..4]`.
pub fn quadro_mp3(b: &[u8]) -> Option<QuadroMp3> {
    if b.len() < 4 || b[0] != 0xFF || b[1] & 0xE0 != 0xE0 {
        return None;
    }
    let versao = (b[1] >> 3) & 3; // 3 = MPEG1, 2 = MPEG2, 0 = MPEG2.5
    let camada = (b[1] >> 1) & 3; // 1 = camada III
    if versao == 1 || camada != 1 {
        return None;
    }
    let ib = usize::from(b[2] >> 4);
    let it = usize::from((b[2] >> 2) & 3);
    if ib == 0 || ib == 15 || it == 3 {
        return None;
    }
    const KBPS1: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
    const KBPS2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let (kbps, taxa) = match versao {
        3 => (KBPS1[ib], [44100, 48000, 32000][it]),
        2 => (KBPS2[ib], [22050, 24000, 16000][it]),
        _ => (KBPS2[ib], [11025, 12000, 8000][it]),
    };
    let amostras = if versao == 3 { 1152 } else { 576 };
    let enchimento = usize::from((b[2] >> 1) & 1);
    let tamanho = (amostras as usize / 8) * kbps as usize * 1000 / taxa as usize + enchimento;
    Some(QuadroMp3 { taxa, kbps, canais: if b[3] >> 6 == 3 { 1 } else { 2 }, amostras, tamanho })
}

/// Percorre um arquivo MP3 quadro a quadro (pulando marca ID3 no começo) e devolve (quadros, duração em ms).
/// Erro se não achar nenhum quadro ou se um quadro apontar para fora do arquivo.
pub fn duracao_mp3(bytes: &[u8]) -> Result<(usize, u64), ErroDeDados> {
    let mut p = 0;
    if bytes.len() > 10 && &bytes[..3] == b"ID3" {
        let n = bytes[6..10].iter().fold(0usize, |a, b| (a << 7) | usize::from(b & 0x7F));
        p = 10 + n;
    }
    let (mut quadros, mut amostras, mut taxa) = (0usize, 0u64, 0u32);
    while p + 4 <= bytes.len() {
        let Some(q) = quadro_mp3(&bytes[p..]) else {
            if quadros == 0 {
                p += 1;
                continue;
            }
            break;
        };
        if q.tamanho < 4 || p + q.tamanho > bytes.len() + 1 {
            break;
        }
        quadros += 1;
        amostras += u64::from(q.amostras);
        taxa = q.taxa;
        p += q.tamanho;
    }
    if quadros == 0 {
        return Err(erro("nenhum quadro MP3".into()));
    }
    Ok((quadros, amostras * 1000 / u64::from(taxa)))
}
