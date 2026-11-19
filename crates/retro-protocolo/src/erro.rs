use std::fmt;

/// Erros do protocolo. Mensagem com prefixo conhecido mas conteúdo malformado vira [`ErroDeProtocolo::Malformada`],
/// guardando o texto original para quem quiser tratá-lo como cru.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroDeProtocolo {
    /// Prefixo conhecido, conteúdo que não segue o formato.
    Malformada { texto: String, motivo: String },
    /// A chave do login é mais curta que a senha.
    ChaveCurta { senha: usize, chave: usize },
    /// Caractere fora do alfabeto de 64 símbolos do protocolo.
    ForaDoAlfabeto(char),
    /// O pacote passou do limite de tamanho sem terminar.
    QuadroGrandeDemais { limite: usize },
}

impl ErroDeProtocolo {
    pub(crate) fn malformada(texto: &str, motivo: impl Into<String>) -> Self {
        ErroDeProtocolo::Malformada { texto: texto.to_owned(), motivo: motivo.into() }
    }
}

impl fmt::Display for ErroDeProtocolo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErroDeProtocolo::Malformada { texto, motivo } => write!(f, "mensagem malformada ({motivo}): {texto:?}"),
            ErroDeProtocolo::ChaveCurta { senha, chave } => {
                write!(f, "a chave tem {chave} caracteres e a senha {senha}; a chave precisa ser pelo menos do tamanho da senha")
            }
            ErroDeProtocolo::ForaDoAlfabeto(c) => write!(f, "caractere fora do alfabeto do protocolo: {c:?}"),
            ErroDeProtocolo::QuadroGrandeDemais { limite } => write!(f, "pacote passou de {limite} bytes sem terminar"),
        }
    }
}

impl std::error::Error for ErroDeProtocolo {}
