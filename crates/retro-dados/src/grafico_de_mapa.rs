//! Gráficos de mapa: o que desenhar em cada célula (fundo, chão, objeto 1, objeto 2), onde e como, e em que folha do
//! pacote está cada símbolo. Especificação: `ESPECIFICACOES/08-graficos-de-mapa.md`.
//!
//! [`pecas_do_mapa`] só precisa do mapa lido; [`GraficosDeMapa`] acha a folha e a animação de cada peça no pacote.

use crate::destino::MapaClaro;
use crate::erro::ErroDeDados;
use crate::folha::{AnimacaoDaFolha, FolhaDeQuadros};
use crate::mapa::posicao_na_tela;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CamadaDoMapa {
    Fundo,
    Chao,
    Objeto1,
    Objeto2,
}

/// Escala com que o programa original desenha uma peça girada um quarto de volta (losango de 53 × 27 deitado).
pub const ESCALA_DO_GIRO: (f32, f32) = (0.5185, 1.9286);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PecaNoMapa {
    pub camada: CamadaDoMapa,
    /// Índice da célula (para o fundo, 0).
    pub celula: usize,
    /// Número do símbolo (chão, objeto ou fundo).
    pub numero: u32,
    /// Origem do símbolo na tela, em pixels do cliente original.
    pub x: f32,
    pub y: f32,
    /// Giro em quartos de volta (0 a 3), no sentido horário.
    pub giro: u8,
    /// Escala horizontal e vertical (negativa = espelhado).
    pub escala: (f32, f32),
    /// Quadro fixo (começando em 0), quando o programa para o símbolo num quadro (chão inclinado). Nenhum = anima.
    pub quadro_fixo: Option<u32>,
    pub interativo: bool,
    /// Ordem de desenho dentro da camada (maior por cima).
    pub profundidade: u32,
}

/// Lista as peças de um mapa na ordem de desenho: fundo, depois chão, objeto 1 e objeto 2, cada camada por célula.
///
/// Regras (lidas do programa original, ver a especificação): só células ativas; chão inclinado (inclinação ≠ 1) fica
/// parado no quadro da inclinação e não gira; chão plano gira `giro × 90°` e, girado um quarto, usa
/// [`ESCALA_DO_GIRO`]; o objeto 1 gira do mesmo jeito só quando o chão é plano; espelhar troca o sinal da escala
/// horizontal; o objeto 2 não gira e pode ser interativo.
pub fn pecas_do_mapa(mapa: &MapaClaro) -> Vec<PecaNoMapa> {
    let mut out = Vec::new();
    if let Some(f) = mapa.campos.get("backgroundNum").and_then(|v| v.trim().parse::<u32>().ok()).filter(|n| *n > 0) {
        out.push(PecaNoMapa {
            camada: CamadaDoMapa::Fundo,
            celula: 0,
            numero: f,
            x: 0.0,
            y: 0.0,
            giro: 0,
            escala: (1.0, 1.0),
            quadro_fixo: None,
            interativo: false,
            profundidade: 0,
        });
    }
    let girar = |giro: u8, espelhado: bool| {
        let mut e = if giro % 2 == 1 { ESCALA_DO_GIRO } else { (1.0, 1.0) };
        if espelhado {
            e.0 = -e.0;
        }
        e
    };
    let mut camadas: [Vec<PecaNoMapa>; 3] = Default::default();
    for (i, c) in mapa.celulas.iter().enumerate() {
        let campos = c.campos();
        if !campos.ativa {
            continue;
        }
        let k = c.camadas();
        let (x, y) = posicao_na_tela(i, mapa.largura, campos.altura);
        let base = PecaNoMapa {
            camada: CamadaDoMapa::Chao,
            celula: i,
            numero: 0,
            x,
            y,
            giro: 0,
            escala: (1.0, 1.0),
            quadro_fixo: None,
            interativo: false,
            profundidade: i as u32,
        };
        let plano = campos.inclinacao == 1;
        if campos.chao != 0 {
            let (giro, quadro_fixo) =
                if plano { (k.giro_do_chao, None) } else { (0, Some(u32::from(campos.inclinacao).saturating_sub(1))) };
            camadas[0].push(PecaNoMapa {
                numero: u32::from(campos.chao),
                giro,
                escala: girar(giro, k.chao_espelhado),
                quadro_fixo,
                ..base
            });
        }
        if campos.objeto1 != 0 {
            let giro = if plano { k.giro_do_objeto1 } else { 0 };
            camadas[1].push(PecaNoMapa {
                camada: CamadaDoMapa::Objeto1,
                numero: u32::from(campos.objeto1),
                giro,
                escala: girar(giro, k.objeto1_espelhado),
                ..base
            });
        }
        if campos.objeto2 != 0 {
            camadas[2].push(PecaNoMapa {
                camada: CamadaDoMapa::Objeto2,
                numero: u32::from(campos.objeto2),
                escala: if k.objeto2_espelhado { (-1.0, 1.0) } else { (1.0, 1.0) },
                interativo: campos.interativo,
                profundidade: i as u32 * 100,
                ..base
            });
        }
    }
    for c in camadas {
        out.extend(c);
    }
    out
}

/// As folhas de gráficos de mapa do pacote (`graficos-de-mapa/<g1, g2, o1..o12, cell>` e `graficos-de-mapa/fundos/*`)
/// e, para cada número, onde ele está. Chão vem das folhas `g*`, objetos das `o*`, fundos de `fundos/*`.
#[derive(Debug, Default)]
pub struct GraficosDeMapa {
    pub folhas: Vec<FolhaDeQuadros>,
    indice: HashMap<(CamadaDoMapa, u32), (usize, usize)>,
}

fn camada_da_pasta(nome: &str) -> Option<CamadaDoMapa> {
    if nome.starts_with('g') {
        Some(CamadaDoMapa::Chao)
    } else if nome.starts_with('o') {
        Some(CamadaDoMapa::Objeto1)
    } else {
        None
    }
}

impl GraficosDeMapa {
    /// Lê as folhas de `<pacote>/graficos-de-mapa`. Pastas que não são folha são ignoradas.
    pub fn abrir(pacote: &Path) -> Result<Self, ErroDeDados> {
        let raiz = pacote.join("graficos-de-mapa");
        let mut g = GraficosDeMapa::default();
        let mut pastas: Vec<(CamadaDoMapa, std::path::PathBuf)> = Vec::new();
        let mut nomes: Vec<_> = std::fs::read_dir(&raiz)?.flatten().map(|e| e.path()).collect();
        nomes.sort();
        for p in nomes {
            let nome = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if nome == "fundos" {
                let mut f: Vec<_> = std::fs::read_dir(&p)?.flatten().map(|e| e.path()).collect();
                f.sort();
                pastas.extend(f.into_iter().map(|x| (CamadaDoMapa::Fundo, x)));
            } else if let Some(c) = camada_da_pasta(&nome) {
                pastas.push((c, p));
            }
        }
        for (camada, p) in pastas {
            if !p.join("folha.json").exists() {
                continue;
            }
            let folha = FolhaDeQuadros::abrir(&p)?;
            let n = g.folhas.len();
            for (k, a) in folha.animacoes.iter().enumerate() {
                let numero = a.numero.or_else(|| a.nome.parse().ok());
                if let Some(numero) = numero {
                    // o primeiro arquivo que traz o número vale (há números repetidos entre arquivos)
                    g.indice.entry((camada, numero)).or_insert((n, k));
                }
            }
            g.folhas.push(folha);
        }
        Ok(g)
    }

    /// Folha e animação de uma peça (objetos 1 e 2 procuram nas mesmas folhas).
    pub fn localizar(&self, peca: &PecaNoMapa) -> Option<(&FolhaDeQuadros, &AnimacaoDaFolha)> {
        let camada = if peca.camada == CamadaDoMapa::Objeto2 { CamadaDoMapa::Objeto1 } else { peca.camada };
        let &(f, a) = self.indice.get(&(camada, peca.numero))?;
        let folha = &self.folhas[f];
        Some((folha, &folha.animacoes[a]))
    }

    pub fn quantos(&self) -> usize {
        self.indice.len()
    }
}

/// Canto superior esquerdo do quadro na tela, para peça sem giro nem espelho: origem − âncora ÷ zoom.
pub fn canto_na_tela(peca: &PecaNoMapa, folha: &FolhaDeQuadros, anim: &AnimacaoDaFolha) -> (f32, f32) {
    let z = folha.zoom.max(1) as f32;
    (peca.x - anim.ancora.0 as f32 / z, peca.y - anim.ancora.1 as f32 / z)
}
