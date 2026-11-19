//! Arquivos de idioma: um arquivo Flash por tipo de dado e língua (`<tipo>_<língua>_<versão>.swf`), cujo código
//! só grava variáveis; e o arquivo de versões (`versions_<língua>.txt`), que diz qual versão de cada tipo vale.

use crate::avm1::variaveis_do_arquivo;
use crate::erro::ErroDeDados;
use crate::swf::ArquivoSwf;
use crate::valor::Valor;
use std::collections::BTreeMap;

/// Variáveis de controle que todo arquivo de idioma traz e que não são dado.
pub const CONTROLE: &[&str] = &["FILE_BEGIN", "FILE_END", "VERSION"];

#[derive(Debug, Clone, PartialEq)]
pub struct ArquivoDeIdioma {
    pub variaveis: BTreeMap<String, Valor>,
}

impl ArquivoDeIdioma {
    pub fn ler(bytes: &[u8]) -> Result<Self, ErroDeDados> {
        let swf = ArquivoSwf::ler(bytes)?;
        Ok(ArquivoDeIdioma { variaveis: variaveis_do_arquivo(&swf)? })
    }

    pub fn abrir(caminho: impl AsRef<std::path::Path>) -> Result<Self, ErroDeDados> {
        Self::ler(&std::fs::read(caminho)?)
    }

    /// Número da versão gravado no próprio arquivo, se houver.
    pub fn versao(&self) -> Option<i64> {
        self.variaveis.get("VERSION").and_then(Valor::como_inteiro)
    }

    /// Variáveis de dado (sem as de controle).
    pub fn dados(&self) -> impl Iterator<Item = (&String, &Valor)> {
        self.variaveis.iter().filter(|(k, _)| !CONTROLE.contains(&k.as_str()))
    }

    pub fn get(&self, nome: &str) -> Option<&Valor> {
        self.variaveis.get(nome)
    }
}

/// Uma linha do arquivo de versões.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersaoDeIdioma {
    pub tipo: String,
    pub lingua: String,
    pub versao: u32,
}

impl VersaoDeIdioma {
    /// Nome do arquivo correspondente na pasta `swf/`.
    pub fn nome_do_arquivo(&self) -> String {
        format!("{}_{}_{}.swf", self.tipo, self.lingua, self.versao)
    }
}

/// Lê `&f=tipo,língua,versão|tipo,língua,versão|...`. Itens malformados são ignorados.
pub fn ler_versoes(texto: &str) -> Vec<VersaoDeIdioma> {
    let corpo = texto.trim();
    let corpo = corpo.strip_prefix("&f=").unwrap_or(corpo);
    corpo
        .split('|')
        .filter_map(|item| {
            let mut c = item.trim().split(',');
            let (tipo, lingua, versao) = (c.next()?, c.next()?, c.next()?);
            Some(VersaoDeIdioma {
                tipo: tipo.to_owned(),
                lingua: lingua.to_owned(),
                versao: versao.trim().parse().ok()?,
            })
        })
        .collect()
}
