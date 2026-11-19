//! Pacote de dados: a pasta, fora do repositório, com tudo o que o jogo em Rust carrega no lugar dos SWF
//! (idioma, mapas, figuras, ilustrações, itens, feitiços, gráficos de mapa, interface, músicas e efeitos).
//! Gerado no computador do autor a partir dos arquivos que ele tem. Especificação: `ESPECIFICACOES/06-pacote-de-dados.md`.
//!
//! O índice `pacote.json` lista cada recurso, com o caminho relativo dentro do pacote, o arquivo de origem e o estado
//! da conversão. Todo recurso visual e sonoro do jogo original tem entrada, convertido ou pendente.

use crate::erro::ErroDeDados;
use serde_json::Value;
use std::path::{Component, Path, PathBuf};

pub const FORMATO: &str = "pacote-1";
pub const NOME_DO_INDICE: &str = "pacote.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipoDeRecurso {
    Idioma,
    Mapa,
    Figura,
    Ilustracao,
    Item,
    Feitico,
    GraficoDeMapa,
    Interface,
    Musica,
    EfeitoSonoro,
    Ambiente,
    Documento,
    Tutorial,
    Outro,
}

impl TipoDeRecurso {
    pub fn de_texto(s: &str) -> Self {
        use TipoDeRecurso as T;
        match s {
            "idioma" => T::Idioma,
            "mapa" => T::Mapa,
            "figura" => T::Figura,
            "ilustracao" => T::Ilustracao,
            "item" => T::Item,
            "feitico" => T::Feitico,
            "grafico_de_mapa" => T::GraficoDeMapa,
            "interface" => T::Interface,
            "musica" => T::Musica,
            "efeito_sonoro" => T::EfeitoSonoro,
            "ambiente" => T::Ambiente,
            "documento" => T::Documento,
            "tutorial" => T::Tutorial,
            _ => T::Outro,
        }
    }

    pub fn eh_som(self) -> bool {
        matches!(self, TipoDeRecurso::Musica | TipoDeRecurso::EfeitoSonoro | TipoDeRecurso::Ambiente)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Estado {
    Convertido,
    /// Tem entrada no índice, mas ainda não foi convertido.
    Pendente,
    /// O conversor rodou e não conseguiu; o motivo vem do registro da conversão.
    Falhou(String),
}

/// As 17 famílias de arquivos do cliente (linhas da tabela "Destino de cada SWF" do `PORTE.md`).
pub const FAMILIAS: [&str; 17] = [
    "mapas",
    "idioma",
    "musicas",
    "efeitos_sonoros",
    "figuras",
    "itens",
    "feiticos",
    "ilustracoes_big",
    "ilustracoes_outras",
    "graficos_de_mapa",
    "clips_soltos",
    "emblemas",
    "icones",
    "cinematicas",
    "documentos",
    "tutoriais",
    "programa",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Recurso {
    /// Identificador estável, como `figura/80`, `musica/32`, `mapa/10354`.
    pub id: String,
    pub tipo: TipoDeRecurso,
    /// Caminho relativo dentro do pacote (arquivo ou pasta).
    pub caminho: String,
    /// Arquivo do jogo original de onde veio (relativo à pasta do cliente).
    pub origem: String,
    /// Família (uma de [`FAMILIAS`]; vazio em índices antigos).
    pub familia: String,
    pub estado: Estado,
    /// Só para sons: toca em laço.
    pub laco: bool,
    /// Só para sons: volume de 0 a 100.
    pub volume: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pacote {
    pub raiz: PathBuf,
    pub versao_do_jogo: String,
    pub gerado_em: String,
    pub recursos: Vec<Recurso>,
}

fn caminho_seguro(c: &str) -> bool {
    !c.is_empty() && Path::new(c).components().all(|p| matches!(p, Component::Normal(_)))
}

impl Pacote {
    /// Lê o índice (`texto`) de um pacote cuja pasta é `raiz`.
    pub fn ler_indice(raiz: &Path, texto: &str) -> Result<Self, ErroDeDados> {
        let v: Value = serde_json::from_str(texto).map_err(|e| ErroDeDados::Formato(format!("pacote: {e}")))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMATO) {
            return Err(ErroDeDados::Formato(format!("pacote: falta formato {FORMATO}")));
        }
        let txt = |o: &Value, c: &str| o.get(c).and_then(Value::as_str).unwrap_or_default().to_owned();
        let mut recursos = Vec::new();
        for r in v.get("recursos").and_then(Value::as_array).ok_or(ErroDeDados::CampoAusente("recursos"))? {
            let caminho = txt(r, "caminho");
            if !caminho_seguro(&caminho) {
                return Err(ErroDeDados::Formato(format!("caminho fora do pacote: {caminho:?}")));
            }
            let id = txt(r, "id");
            if id.is_empty() {
                return Err(ErroDeDados::CampoAusente("id"));
            }
            recursos.push(Recurso {
                id,
                tipo: TipoDeRecurso::de_texto(&txt(r, "tipo")),
                caminho,
                origem: txt(r, "origem"),
                familia: txt(r, "familia"),
                estado: match txt(r, "estado").as_str() {
                    "convertido" => Estado::Convertido,
                    "falhou" => Estado::Falhou(txt(r, "motivo")),
                    _ => Estado::Pendente,
                },
                laco: r.get("laco").and_then(Value::as_bool).unwrap_or(false),
                volume: r.get("volume").and_then(Value::as_u64).map_or(100, |n| n.min(100) as u8),
            });
        }
        let mut ids: Vec<&str> = recursos.iter().map(|r| r.id.as_str()).collect();
        ids.sort_unstable();
        if let Some(w) = ids.windows(2).find(|w| w[0] == w[1]) {
            return Err(ErroDeDados::Formato(format!("id repetido: {}", w[0])));
        }
        Ok(Pacote {
            raiz: raiz.to_owned(),
            versao_do_jogo: txt(&v, "versao_do_jogo"),
            gerado_em: txt(&v, "gerado_em"),
            recursos,
        })
    }

    /// Abre a pasta do pacote (lê `pacote.json`).
    pub fn abrir(raiz: &Path) -> Result<Self, ErroDeDados> {
        Self::ler_indice(raiz, &std::fs::read_to_string(raiz.join(NOME_DO_INDICE))?)
    }

    /// Abre o pacote indicado pela variável de ambiente `DOFUS_RETRO_DADOS`.
    pub fn abrir_do_ambiente() -> Result<Self, ErroDeDados> {
        let raiz =
            crate::destino::pasta_de_dados().ok_or(ErroDeDados::CampoAusente(crate::destino::VARIAVEL_DA_PASTA))?;
        Self::abrir(&raiz)
    }

    pub fn recurso(&self, id: &str) -> Option<&Recurso> {
        self.recursos.iter().find(|r| r.id == id)
    }

    /// Caminho completo de um recurso convertido.
    pub fn caminho_de(&self, id: &str) -> Option<PathBuf> {
        self.recurso(id).filter(|r| r.estado == Estado::Convertido).map(|r| self.raiz.join(&r.caminho))
    }

    /// Recursos ainda não convertidos (pendentes ou que falharam).
    pub fn pendentes(&self) -> impl Iterator<Item = &Recurso> {
        self.recursos.iter().filter(|r| r.estado != Estado::Convertido)
    }

    /// Completude por família: (família, total, convertidos, falhas), na ordem de [`FAMILIAS`] (e as que sobrarem).
    pub fn completude(&self) -> Vec<(String, usize, usize, usize)> {
        let mut ordem: Vec<String> = FAMILIAS.iter().map(|s| (*s).to_owned()).collect();
        for r in &self.recursos {
            if !ordem.contains(&r.familia) {
                ordem.push(r.familia.clone());
            }
        }
        ordem
            .into_iter()
            .map(|f| {
                let rs: Vec<&Recurso> = self.recursos.iter().filter(|r| r.familia == f).collect();
                let ok = rs.iter().filter(|r| r.estado == Estado::Convertido).count();
                let falhas = rs.iter().filter(|r| matches!(r.estado, Estado::Falhou(_))).count();
                (f, rs.len(), ok, falhas)
            })
            .collect()
    }

    /// Recursos marcados como convertidos cujo arquivo ou pasta não existe.
    pub fn conferir(&self) -> Vec<&Recurso> {
        self.recursos
            .iter()
            .filter(|r| r.estado == Estado::Convertido && !self.raiz.join(&r.caminho).exists())
            .collect()
    }
}
